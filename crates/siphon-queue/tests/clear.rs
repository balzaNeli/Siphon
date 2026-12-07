//! Clearing finished downloads from the list never touches the files on disk.

mod support;

use std::sync::Arc;
use std::time::Duration;

use siphon_core::limiter::SpeedLimiter;
use siphon_core::state::DownloadState;
use siphon_queue::manager::{AddOptions, QueueConfig, QueueManager};
use siphon_store::db::Database;
use support::FakeEngine;
use url::Url;

fn url(name: &str) -> Url {
    Url::parse(&format!("https://example.com/{name}")).unwrap()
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
async fn clears_completed_downloads_and_keeps_their_files() {
    let engine = Arc::new(FakeEngine::new(vec![7u8; 1024]));
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        engine,
        db.clone(),
        QueueConfig::default(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();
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
    let paused = queue
        .add(url("c.zip"), AddOptions::new(path.clone()))
        .await
        .unwrap();
    queue.pause(paused).await.unwrap();
    wait_for(&db, paused, DownloadState::Paused).await;

    let finished: Vec<_> = [first, second]
        .iter()
        .map(|id| db.get_download(*id).unwrap().unwrap().filename)
        .collect();

    let mut cleared = queue.clear_completed().await.unwrap();
    cleared.sort();
    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(cleared, expected);

    let left: Vec<_> = db.list_downloads().unwrap().iter().map(|r| r.id).collect();
    assert_eq!(left, vec![paused]);
    for filename in finished {
        assert_eq!(std::fs::read(path.join(filename)).unwrap(), vec![7u8; 1024]);
    }
}

#[tokio::test(start_paused = true)]
async fn clearing_with_nothing_completed_is_a_no_op() {
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        Arc::new(FakeEngine::new(vec![1u8; 16])),
        db.clone(),
        QueueConfig::default(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    assert!(queue.clear_completed().await.unwrap().is_empty());
}
