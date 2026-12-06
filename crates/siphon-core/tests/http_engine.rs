mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use siphon_core::engine::{DownloadEngine, EngineEvent};
use siphon_core::http::engine::HttpDownloadEngine;
use siphon_core::state::DownloadState;
use siphon_core::types::{DownloadSpec, DownloadTask};
use support::{TestServer, FILE};
use uuid::Uuid;

fn spec(server: &TestServer, path: &str, dir: &std::path::Path) -> DownloadSpec {
    DownloadSpec {
        id: Uuid::new_v4(),
        url: server.url(path),
        destination_dir: dir.to_path_buf(),
        filename: "file.bin".to_string(),
        connections: 4,
    }
}

#[tokio::test]
async fn downloads_a_file_without_range_support() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::new(reqwest::Client::new());
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    };

    let handle = engine
        .start(
            DownloadTask {
                spec: spec(&server, "/no-range", dir.path()),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(
        std::fs::read(dir.path().join("file.bin"))
            .unwrap()
            .as_slice(),
        FILE.as_slice()
    );
    assert!(events.lock().unwrap().iter().any(|event| matches!(
        event,
        EngineEvent::Progress { downloaded_bytes, .. } if *downloaded_bytes > 0
    )));
}

#[tokio::test]
async fn steals_from_a_slow_connection() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(2, 256 * 1024);

    let handle = engine
        .start(
            DownloadTask {
                spec: spec(&server, "/slow-range?slow_ms=50", dir.path()),
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(
        std::fs::read(dir.path().join("file.bin"))
            .unwrap()
            .as_slice(),
        FILE.as_slice()
    );
    assert!(outcome.stats.steals >= 1, "nenhum roubo de chunk aconteceu");
}

#[tokio::test]
async fn pause_stops_the_stream_and_returns_resume_state() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(1, 1024 * 1024);
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    };

    let handle = engine
        .start(
            DownloadTask {
                spec: spec(&server, "/slow?delay_ms=20", dir.path()),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();

    let events_probe = events.clone();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let progressed = events_probe.lock().unwrap().iter().any(|event| {
                matches!(
                    event,
                    EngineEvent::Progress { downloaded_bytes, .. } if *downloaded_bytes > 0
                )
            });
            if progressed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("no progress before timeout");

    handle.pause();
    let outcome = handle.wait().await.unwrap();

    assert_eq!(outcome.state, DownloadState::Paused);
    let resume = outcome.resume.expect("resume state");
    assert!(!resume.chunks.is_empty());
    assert!(outcome.downloaded_bytes < FILE.len() as u64);

    let partial = std::fs::read(dir.path().join("file.bin")).unwrap();
    let downloaded = outcome.downloaded_bytes as usize;
    assert_eq!(&partial[..downloaded], &FILE[..downloaded]);
}
