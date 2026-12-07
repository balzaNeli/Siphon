//! Clearing finished (completed or cancelled) downloads from the list never touches
//! the files on disk.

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

fn url(name: &str) -> Url {
    Url::parse(&format!("https://example.com/{name}")).unwrap()
}

fn queue_with(engine: FakeEngine, db: &Arc<Database>) -> Arc<QueueManager> {
    let queue = Arc::new(QueueManager::new(
        Arc::new(engine),
        db.clone(),
        QueueConfig::default(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();
    queue
}

async fn wait_for(db: &Database, id: uuid::Uuid, state: DownloadState) {
    for _ in 0..200 {
        if db.get_download(id).unwrap().map(|record| record.state) == Some(state) {
            return;
        }
        tokio::time::advance(Duration::from_millis(50)).await;
        tokio::task::yield_now().await;
    }
    panic!("download never reached {state:?}");
}

#[tokio::test(start_paused = true)]
async fn clears_completed_and_cancelled_downloads_keeping_files() {
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(FakeEngine::new(vec![7u8; 1024]), &db);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();

    let first = queue
        .add(url("a.zip"), AddOptions::new(path.clone()))
        .await
        .unwrap();
    let second = queue
        .add(url("b.zip"), AddOptions::new(path.clone()))
        .await
        .unwrap();
    wait_for(&db, first, DownloadState::Completed).await;
    wait_for(&db, second, DownloadState::Completed).await;
    let cancelled = queue
        .add(url("c.zip"), AddOptions::new(path.clone()))
        .await
        .unwrap();
    queue.cancel(cancelled).await.unwrap();
    wait_for(&db, cancelled, DownloadState::Cancelled).await;
    let paused = queue
        .add(url("d.zip"), AddOptions::new(path.clone()))
        .await
        .unwrap();
    queue.pause(paused).await.unwrap();
    wait_for(&db, paused, DownloadState::Paused).await;

    let finished: Vec<_> = [first, second]
        .iter()
        .map(|id| db.get_download(*id).unwrap().unwrap().filename)
        .collect();

    let mut cleared = queue.clear_finished().await.unwrap();
    cleared.sort();
    let mut expected = vec![first, second, cancelled];
    expected.sort();
    assert_eq!(cleared, expected);

    let left: Vec<_> = db.list_downloads().unwrap().iter().map(|r| r.id).collect();
    assert_eq!(left, vec![paused]);
    for filename in finished {
        assert_eq!(std::fs::read(path.join(filename)).unwrap(), vec![7u8; 1024]);
    }
}

#[tokio::test(start_paused = true)]
async fn keeps_failed_downloads_so_they_can_be_retried() {
    let db = Arc::new(Database::open_in_memory().unwrap());
    let engine = FakeEngine::failing(EngineError::new(ErrorKind::DiskFull, "disco cheio"));
    let queue = queue_with(engine, &db);
    let dir = tempfile::tempdir().unwrap();
    let failed = queue
        .add(url("a.zip"), AddOptions::new(dir.path().to_path_buf()))
        .await
        .unwrap();
    wait_for(&db, failed, DownloadState::Failed).await;

    assert!(queue.clear_finished().await.unwrap().is_empty());
    assert!(db.get_download(failed).unwrap().is_some());
}

#[tokio::test(start_paused = true)]
async fn clearing_an_empty_list_is_a_no_op() {
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = queue_with(FakeEngine::new(vec![1u8; 16]), &db);
    assert!(queue.clear_finished().await.unwrap().is_empty());
}
