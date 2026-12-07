mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use siphon_core::engine::{DownloadEngine, EngineEvent};
use siphon_core::http::engine::HttpDownloadEngine;
use siphon_core::protocol::Protocol;
use siphon_core::retry::ErrorKind;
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
        // 0 = use the engine's default connection count.
        connections: 0,
        protocol: Protocol::Http,
        media_format: None,
    }
}

async fn wait_for_progress(events: &Arc<Mutex<Vec<EngineEvent>>>) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let progressed = events.lock().unwrap().iter().any(|event| {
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
}

#[tokio::test]
async fn resumes_from_saved_chunks() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(2, 256 * 1024);
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    };
    let download_spec = spec(&server, "/slow?delay_ms=20", dir.path());

    let handle = engine
        .start(
            DownloadTask {
                spec: download_spec.clone(),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();
    wait_for_progress(&events).await;
    handle.pause();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Paused);
    let resume = outcome.resume.expect("resume state");
    assert!(outcome.downloaded_bytes < FILE.len() as u64);

    let handle = engine
        .start(
            DownloadTask {
                spec: download_spec,
                resume: Some(resume),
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
}

#[tokio::test]
async fn rejects_resume_when_resource_changed() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(1, 1024 * 1024);
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    };
    let download_spec = spec(&server, "/changed", dir.path());

    let handle = engine
        .start(
            DownloadTask {
                spec: download_spec.clone(),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();
    wait_for_progress(&events).await;
    handle.pause();
    let outcome = handle.wait().await.unwrap();
    let resume = outcome.resume.expect("resume state");
    let file_before = std::fs::read(dir.path().join("file.bin")).unwrap();

    server.set_changed(true);
    let error = engine
        .start(
            DownloadTask {
                spec: download_spec,
                resume: Some(resume),
            },
            Arc::new(|_| {}),
        )
        .await
        .expect_err("resume should be rejected");
    assert_eq!(error.kind, ErrorKind::ResourceChanged);
    assert_eq!(
        std::fs::read(dir.path().join("file.bin")).unwrap(),
        file_before
    );
}

#[tokio::test]
async fn retries_transient_connection_drops() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let engine = HttpDownloadEngine::with_config(1, 1024 * 1024);

    let handle = engine
        .start(
            DownloadTask {
                spec: spec(&server, "/flaky", dir.path()),
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert!(outcome.stats.retries >= 2, "esperava ao menos 2 retries");
    assert_eq!(
        std::fs::read(dir.path().join("file.bin"))
            .unwrap()
            .as_slice(),
        FILE.as_slice()
    );
}

#[tokio::test]
async fn updates_expired_url_without_restarting() {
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
                spec: spec(&server, "/token?token=velho", dir.path()),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();

    let events_probe = events.clone();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let awaiting = events_probe
                .lock()
                .unwrap()
                .iter()
                .any(|event| matches!(event, EngineEvent::State(DownloadState::AwaitingUrl)));
            if awaiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never reached awaiting url");

    handle.update_url(server.url("/token?token=novo"));
    let outcome = handle.wait().await.unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(
        std::fs::read(dir.path().join("file.bin"))
            .unwrap()
            .as_slice(),
        FILE.as_slice()
    );
    let requests = server.requests();
    assert!(
        requests
            .iter()
            .any(|request| request.path.contains("token=novo")
                && request.range.is_some_and(|(start, _)| start > 0)),
        "nenhuma continuação a partir de offset > 0 na URL nova: {requests:?}"
    );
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

fn recorder() -> (
    Arc<Mutex<Vec<EngineEvent>>>,
    siphon_core::engine::ProgressListener,
) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let listener = {
        let events = events.clone();
        Arc::new(move |event| events.lock().unwrap().push(event))
    };
    (events, listener)
}

async fn pause_midway(
    engine: &HttpDownloadEngine,
    download_spec: DownloadSpec,
) -> siphon_core::types::ResumeState {
    let (events, listener) = recorder();
    let handle = engine
        .start(
            DownloadTask {
                spec: download_spec,
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();
    wait_for_progress(&events).await;
    handle.pause();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Paused);
    outcome.resume.expect("resume state")
}

fn read_file(dir: &std::path::Path) -> Vec<u8> {
    std::fs::read(dir.join("file.bin")).unwrap()
}

#[tokio::test]
async fn resumes_multi_connection_state_with_a_single_connection() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let mut download_spec = spec(&server, "/slow?delay_ms=20", dir.path());
    download_spec.connections = 4;
    let resume = pause_midway(
        &HttpDownloadEngine::with_config(4, 256 * 1024),
        download_spec.clone(),
    )
    .await;
    assert!(
        resume.sequential_offset().is_none(),
        "expected scattered chunks"
    );

    download_spec.connections = 1;
    let handle = HttpDownloadEngine::with_config(1, 256 * 1024)
        .start(
            DownloadTask {
                spec: download_spec,
                resume: Some(resume),
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(read_file(dir.path()), FILE.as_slice());
}

#[tokio::test]
async fn resumes_single_stream_state_with_many_connections() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let mut download_spec = spec(&server, "/slow?delay_ms=20", dir.path());
    download_spec.connections = 1;
    let resume = pause_midway(
        &HttpDownloadEngine::with_config(1, 256 * 1024),
        download_spec.clone(),
    )
    .await;

    download_spec.connections = 4;
    let handle = HttpDownloadEngine::with_config(4, 256 * 1024)
        .start(
            DownloadTask {
                spec: download_spec,
                resume: Some(resume),
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(read_file(dir.path()), FILE.as_slice());
}

#[tokio::test]
async fn connection_count_comes_from_the_task() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let mut download_spec = spec(&server, "/file.bin", dir.path());
    download_spec.connections = 1;
    let handle = HttpDownloadEngine::with_config(8, 256 * 1024)
        .start(
            DownloadTask {
                spec: download_spec,
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    handle.wait().await.unwrap();
    let ranged = server
        .requests()
        .iter()
        .filter(|request| request.method == "GET" && request.range.is_some_and(|(_, end)| end > 0))
        .count();
    assert_eq!(ranged, 0, "a single connection must not split the file");
}

#[tokio::test]
async fn retries_a_stalled_connection_after_read_timeout() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::Client::builder()
        .read_timeout(Duration::from_millis(300))
        .build()
        .unwrap();
    let engine = HttpDownloadEngine::new(client).with_connections(1);
    let mut download_spec = spec(&server, "/stall", dir.path());
    download_spec.connections = 1;
    let handle = engine
        .start(
            DownloadTask {
                spec: download_spec,
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = tokio::time::timeout(Duration::from_secs(20), handle.wait())
        .await
        .expect("download hung on a stalled connection")
        .unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(read_file(dir.path()), FILE.as_slice());
}

#[tokio::test]
async fn rejects_ranges_answered_from_the_wrong_offset() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let handle = HttpDownloadEngine::with_config(2, 256 * 1024)
        .start(
            DownloadTask {
                spec: spec(&server, "/bad-range", dir.path()),
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let error = handle
        .wait()
        .await
        .expect_err("misplaced bytes must not be accepted");
    assert_eq!(error.kind, ErrorKind::ResourceChanged);
}

#[tokio::test]
async fn restarts_from_zero_when_a_rangeless_stream_drops() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let handle = HttpDownloadEngine::with_config(4, 256 * 1024)
        .start(
            DownloadTask {
                spec: spec(&server, "/flaky-no-range", dir.path()),
                resume: None,
            },
            Arc::new(|_| {}),
        )
        .await
        .unwrap();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(read_file(dir.path()), FILE.as_slice());
}

#[tokio::test]
async fn multi_connection_download_waits_for_a_new_url() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let (events, listener) = recorder();
    let handle = HttpDownloadEngine::with_config(2, 256 * 1024)
        .start(
            DownloadTask {
                spec: spec(&server, "/token?token=velho", dir.path()),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let awaiting = events
                .lock()
                .unwrap()
                .iter()
                .any(|event| matches!(event, EngineEvent::State(DownloadState::AwaitingUrl)));
            if awaiting {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never reached awaiting url");

    handle.update_url(server.url("/token?token=novo"));
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(read_file(dir.path()), FILE.as_slice());
}

#[tokio::test]
async fn pausing_while_awaiting_a_url_keeps_progress() {
    let server = TestServer::spawn().await;
    let dir = tempfile::tempdir().unwrap();
    let (events, listener) = recorder();
    let handle = HttpDownloadEngine::with_config(2, 256 * 1024)
        .start(
            DownloadTask {
                spec: spec(&server, "/token?token=velho", dir.path()),
                resume: None,
            },
            listener,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !events
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, EngineEvent::State(DownloadState::AwaitingUrl)))
        {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("never reached awaiting url");

    handle.pause();
    let outcome = handle.wait().await.unwrap();
    assert_eq!(outcome.state, DownloadState::Paused);
    let resume = outcome.resume.expect("resume state");
    assert_eq!(resume.covered_bytes(), outcome.downloaded_bytes);
    assert_eq!(resume.total_bytes, FILE.len() as u64);
}
