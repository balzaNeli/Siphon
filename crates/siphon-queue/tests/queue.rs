mod support;

use std::sync::Arc;
use std::time::Duration;

use siphon_core::limiter::SpeedLimiter;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_queue::manager::{AddOptions, QueueConfig, QueueManager};
use siphon_store::db::Database;
use support::FakeEngine;
use url::Url;

fn url() -> Url {
    Url::parse("https://example.com/file.zip").unwrap()
}

fn config() -> QueueConfig {
    QueueConfig {
        max_active_downloads: 3,
        connections_per_download: 8,
        min_chunk_bytes: 1024 * 1024,
        max_retries: 10,
        verify_hash_by_default: false,
    }
}

fn destination() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    (dir, path)
}

async fn settle(db: &Database, expected: usize) {
    for _ in 0..100 {
        let completed = db
            .list_downloads()
            .unwrap()
            .iter()
            .filter(|record| record.state == DownloadState::Completed)
            .count();
        if completed >= expected {
            return;
        }
        tokio::time::advance(Duration::from_millis(100)).await;
        tokio::task::yield_now().await;
    }
    panic!("downloads did not settle");
}

#[tokio::test(start_paused = true)]
async fn never_exceeds_max_active_downloads() {
    let engine = Arc::new(FakeEngine::new(vec![7u8; 4096]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine.clone(),
        db.clone(),
        config(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();

    let (dir, path) = destination();
    for i in 0..5 {
        let folder = path.join(format!("d{i}"));
        std::fs::create_dir_all(&folder).unwrap();
        queue.add(url(), AddOptions::new(folder)).await.unwrap();
    }
    settle(&db, 5).await;
    assert_eq!(engine.max_concurrent(), 3);
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn persists_chunk_snapshot_on_pause() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 64 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        config(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();

    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    tokio::time::advance(Duration::from_millis(30)).await;
    tokio::task::yield_now().await;
    queue.pause(id).await.unwrap();
    for _ in 0..10 {
        tokio::time::advance(Duration::from_millis(10)).await;
        tokio::task::yield_now().await;
    }

    let record = db.get_download(id).unwrap().unwrap();
    assert_eq!(record.state, DownloadState::Paused);
    assert!(!db.list_chunks(id).unwrap().is_empty());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn persists_fatal_engine_error_as_failed() {
    let engine = Arc::new(FakeEngine::failing(EngineError::new(
        ErrorKind::DiskFull,
        "disco cheio",
    )));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        config(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();

    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    for _ in 0..10 {
        tokio::time::advance(Duration::from_millis(10)).await;
        tokio::task::yield_now().await;
    }

    let record = db.get_download(id).unwrap().unwrap();
    assert_eq!(record.state, DownloadState::Failed);
    assert_eq!(record.error_message.as_deref(), Some("disco cheio"));
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn verifies_hash_on_completion_when_enabled() {
    let engine = Arc::new(FakeEngine::new(b"abc".to_vec()));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let mut cfg = config();
    cfg.verify_hash_by_default = true;
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        cfg,
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();

    let (dir, path) = destination();
    queue.add(url(), AddOptions::new(path)).await.unwrap();
    settle(&db, 1).await;

    let record = db.list_downloads().unwrap().into_iter().next().unwrap();
    assert_eq!(record.hash_status, "verified");
    assert_eq!(
        record.computed_hash.as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    drop(dir);
}
