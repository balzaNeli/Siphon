mod support;

use std::sync::Arc;
use std::time::Duration;

use siphon_core::hash::HashAlgorithm;
use siphon_core::limiter::SpeedLimiter;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_queue::manager::{AddOptions, QueueConfig, QueueManager};
use siphon_store::db::Database;
use siphon_store::models::{ChunkRecord, ChunkStatus};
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
    let mut settings = db.get_settings().unwrap();
    settings.verify_hash_by_default = true;
    db.save_settings(&settings).unwrap();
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

#[tokio::test(start_paused = true)]
async fn fails_when_expected_hash_mismatches() {
    let engine = Arc::new(FakeEngine::new(b"abc".to_vec()));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        config(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();

    let (dir, path) = destination();
    let options = AddOptions {
        destination_dir: path,
        expected_hash: Some("0".repeat(64)),
        hash_algo: Some(HashAlgorithm::Sha256),
        ..AddOptions::new(std::path::PathBuf::new())
    };
    let id = queue.add(url(), options).await.unwrap();
    for _ in 0..100 {
        if db.get_download(id).unwrap().unwrap().state == DownloadState::Failed {
            break;
        }
        tokio::time::advance(Duration::from_millis(100)).await;
        tokio::task::yield_now().await;
    }

    let record = db.get_download(id).unwrap().unwrap();
    assert_eq!(record.state, DownloadState::Failed);
    assert_eq!(record.hash_status, "mismatch");
    assert_eq!(
        record.error_message.as_deref(),
        Some("O hash não corresponde ao valor esperado")
    );
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn restart_clears_chunks_and_requeues() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 16]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        config(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    db.update_download_state(id, DownloadState::Failed, None)
        .unwrap();
    db.update_download_progress(id, 10, 2).unwrap();
    db.replace_chunks(
        id,
        &[ChunkRecord {
            index: 0,
            start: 0,
            end: 10,
            downloaded: 10,
            status: ChunkStatus::Done,
        }],
    )
    .unwrap();

    queue.restart(id).await.unwrap();

    let record = db.get_download(id).unwrap().unwrap();
    assert_eq!(record.state, DownloadState::Queued);
    assert_eq!(record.downloaded_bytes, 0);
    assert!(db.list_chunks(id).unwrap().is_empty());
    drop(dir);
}

fn queue_with(engine: Arc<FakeEngine>, db: &Arc<Database>, cfg: QueueConfig) -> Arc<QueueManager> {
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        cfg,
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();
    queue
}

async fn tick(times: usize, step_ms: u64) {
    for _ in 0..times {
        tokio::time::advance(Duration::from_millis(step_ms)).await;
        tokio::task::yield_now().await;
    }
}

async fn wait_for_state(db: &Database, id: uuid::Uuid, state: DownloadState) {
    for _ in 0..200 {
        if db.get_download(id).unwrap().map(|record| record.state) == Some(state) {
            return;
        }
        tick(1, 50).await;
    }
    panic!(
        "download never reached {state}: {:?}",
        db.get_download(id).unwrap().map(|record| record.state)
    );
}

#[tokio::test(start_paused = true)]
async fn pause_while_starting_is_not_lost() {
    let engine =
        Arc::new(FakeEngine::new(vec![1u8; 4096]).with_start_delay(Duration::from_secs(2)));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    tick(2, 10).await;
    assert_eq!(
        db.get_download(id).unwrap().unwrap().state,
        DownloadState::Probing
    );

    queue.pause(id).await.unwrap();
    tick(100, 100).await;
    assert_eq!(
        db.get_download(id).unwrap().unwrap().state,
        DownloadState::Paused
    );
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn cancel_while_starting_is_not_lost() {
    let engine =
        Arc::new(FakeEngine::new(vec![1u8; 4096]).with_start_delay(Duration::from_secs(2)));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let id = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    tick(2, 10).await;
    queue.cancel(id).await.unwrap();
    tick(100, 100).await;
    assert_eq!(
        db.get_download(id).unwrap().unwrap().state,
        DownloadState::Cancelled
    );
    assert!(!path.join("file.zip").exists());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn concurrent_downloads_never_share_a_file() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 4096]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let first = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    let second = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    let names = [first, second].map(|id| db.get_download(id).unwrap().unwrap().filename);
    assert_eq!(names, ["file.zip".to_string(), "file (1).zip".to_string()]);
    settle(&db, 2).await;
    assert!(path.join("file.zip").exists());
    assert!(path.join("file (1).zip").exists());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn downloads_into_a_partial_file_renamed_on_completion() {
    let engine = Arc::new(FakeEngine::new(vec![3u8; 2048]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    settle(&db, 1).await;
    assert_eq!(
        std::fs::read(path.join("file.zip")).unwrap(),
        vec![3u8; 2048]
    );
    assert!(!path.join("file.zip.part").exists());
    let record = db.list_downloads().unwrap().into_iter().next().unwrap();
    assert!(record.started_at.is_some());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn cancel_deletes_the_partial_file() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 64 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let id = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    wait_for_state(&db, id, DownloadState::Downloading).await;
    std::fs::write(path.join("file.zip.part"), b"partial").unwrap();
    queue.cancel(id).await.unwrap();
    wait_for_state(&db, id, DownloadState::Cancelled).await;
    assert!(!path.join("file.zip.part").exists());
    assert!(db.list_chunks(id).unwrap().is_empty());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn removing_a_running_download_cleans_up_without_failing_it() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 64 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let mut events = queue.subscribe_events();
    let (dir, path) = destination();
    let id = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    wait_for_state(&db, id, DownloadState::Downloading).await;
    std::fs::write(path.join("file.zip.part"), b"partial").unwrap();

    queue.remove(id, true).await.unwrap();
    assert!(db.get_download(id).unwrap().is_none());
    tick(50, 50).await;
    assert!(!path.join("file.zip.part").exists());
    while let Ok(event) = events.try_recv() {
        let siphon_queue::manager::QueueEvent::StateChanged { state, .. } = event;
        assert_ne!(
            state,
            DownloadState::Failed,
            "a removed download must not fail"
        );
    }
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn restart_while_running_starts_over() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 32 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine.clone(), &db, config());
    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    wait_for_state(&db, id, DownloadState::Downloading).await;
    queue.restart(id).await.unwrap();
    settle(&db, 1).await;
    assert!(engine.starts.load(std::sync::atomic::Ordering::SeqCst) >= 2);
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn transient_start_failures_are_retried() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 1024]).with_transient_failures(2));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine.clone(), &db, config());
    let (dir, path) = destination();
    queue.add(url(), AddOptions::new(path)).await.unwrap();
    settle(&db, 1).await;
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 3);
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn hash_mismatch_clears_chunks_so_retry_downloads_again() {
    let engine = Arc::new(FakeEngine::new(b"abc".to_vec()));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let options = AddOptions {
        destination_dir: path,
        expected_hash: Some("0".repeat(64)),
        hash_algo: Some(HashAlgorithm::Sha256),
        ..AddOptions::new(std::path::PathBuf::new())
    };
    let id = queue.add(url(), options).await.unwrap();
    wait_for_state(&db, id, DownloadState::Failed).await;
    assert!(db.list_chunks(id).unwrap().is_empty());
    assert_eq!(db.get_download(id).unwrap().unwrap().downloaded_bytes, 0);
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn rejects_malformed_expected_hashes() {
    let engine = Arc::new(FakeEngine::new(b"abc".to_vec()));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let options = AddOptions {
        destination_dir: path,
        expected_hash: Some("not-a-hash".into()),
        hash_algo: Some(HashAlgorithm::Sha256),
        ..AddOptions::new(std::path::PathBuf::new())
    };
    assert!(queue.add(url(), options).await.is_err());
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn settings_reject_zero_slots_and_apply_new_limits_live() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 64 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let mut cfg = config();
    cfg.max_active_downloads = 1;
    let queue = queue_with(engine.clone(), &db, cfg);

    let zero = siphon_store::models::SettingsPatch {
        max_active_downloads: Some(0),
        ..Default::default()
    };
    assert!(queue.save_settings(zero).await.is_err());

    let (dir, path) = destination();
    for i in 0..3 {
        let folder = path.join(format!("d{i}"));
        queue.add(url(), AddOptions::new(folder)).await.unwrap();
    }
    tick(5, 10).await;
    assert_eq!(engine.max_concurrent(), 1);

    let three = siphon_store::models::SettingsPatch {
        max_active_downloads: Some(3),
        ..Default::default()
    };
    queue.save_settings(three).await.unwrap();
    tick(5, 10).await;
    assert!(engine.max_concurrent() > 1, "new slots were not used");
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn finished_downloads_keep_their_url() {
    let engine = Arc::new(FakeEngine::new(vec![1u8; 16]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(engine, &db, config());
    let (dir, path) = destination();
    let id = queue.add(url(), AddOptions::new(path)).await.unwrap();
    settle(&db, 1).await;
    let other = Url::parse("https://example.com/other.zip").unwrap();
    assert!(queue.update_url(id, other).await.is_err());
    assert_eq!(
        db.get_download(id).unwrap().unwrap().state,
        DownloadState::Completed
    );
    drop(dir);
}

#[tokio::test(start_paused = true)]
async fn shutdown_leaves_waiting_downloads_queued() {
    let engine = Arc::new(FakeEngine::new(vec![1; 64 * 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        QueueConfig {
            max_active_downloads: 1,
            ..config()
        },
        Arc::new(SpeedLimiter::new(None)),
    ));
    let (_dir, path) = destination();
    let first = queue
        .add(url(), AddOptions::new(path.clone()))
        .await
        .unwrap();
    let second = queue.add(url(), AddOptions::new(path)).await.unwrap();
    queue.start();
    tokio::task::yield_now().await;
    assert!(!queue.shutdown(Duration::ZERO).await);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(queue.shutdown(Duration::from_secs(1)).await);
    let states = [first, second].map(|id| db.get_download(id).unwrap().unwrap().state);
    assert!(states.contains(&DownloadState::Queued), "{states:?}");
    assert!(states.contains(&DownloadState::Paused), "{states:?}");
}
