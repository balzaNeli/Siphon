//! Choosing MP3 or MP4 turns a URL into a media capture producing that file.

mod support;

use std::sync::Arc;
use std::time::Duration;

use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::{MediaFormat, Protocol};
use siphon_core::router::EngineRouter;
use siphon_core::state::DownloadState;
use siphon_queue::manager::{AddOptions, QueueConfig, QueueError, QueueManager};
use siphon_store::db::Database;
use support::{FakeEngine, FolderEngine};
use url::Url;
use uuid::Uuid;

struct Harness {
    queue: Arc<QueueManager>,
    db: Arc<Database>,
    media: Arc<FolderEngine>,
    _dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

fn harness(media: FolderEngine) -> Harness {
    let media = Arc::new(media);
    let router = EngineRouter::new(Arc::new(FakeEngine::new(vec![1u8; 64])))
        .with(Protocol::Media, media.clone());
    let db = Arc::new(Database::open_in_memory().unwrap());
    let queue = Arc::new(QueueManager::new(
        router,
        db.clone(),
        QueueConfig::default(),
        Arc::new(SpeedLimiter::new(None)),
    ));
    queue.start();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    Harness {
        queue,
        db,
        media,
        _dir: dir,
        path,
    }
}

async fn wait_for_state(db: &Database, id: Uuid, state: DownloadState) {
    for _ in 0..200 {
        if db.get_download(id).unwrap().map(|record| record.state) == Some(state) {
            return;
        }
        tokio::time::advance(Duration::from_millis(50)).await;
        tokio::task::yield_now().await;
    }
    panic!(
        "download never reached {state}: {:?}",
        db.get_download(id).unwrap()
    );
}

fn youtube() -> Url {
    Url::parse("https://www.youtube.com/watch?v=abc").unwrap()
}

#[tokio::test(start_paused = true)]
async fn mp3_forces_a_capture_named_after_the_format() {
    let h = harness(FolderEngine::new("Song.webm", &[("Song.mp3", b"audio")]));
    let mut options = AddOptions::new(h.path.clone());
    options.media_format = Some(MediaFormat::Mp3);

    // `kind` stays Auto: the format alone makes it a capture.
    let id = h.queue.add(youtube(), options).await.unwrap();
    let added = h.db.get_download(id).unwrap().unwrap();
    assert_eq!(added.protocol, Protocol::Media);
    assert_eq!(added.media_format, Some(MediaFormat::Mp3));
    assert_eq!(added.filename, "Song.mp3");

    wait_for_state(&h.db, id, DownloadState::Completed).await;
    assert_eq!(
        *h.media.formats.lock().unwrap(),
        vec![Some(MediaFormat::Mp3)]
    );
    assert_eq!(std::fs::read(h.path.join("Song.mp3")).unwrap(), b"audio");
}

#[tokio::test(start_paused = true)]
async fn mp4_keeps_its_choice_when_resumed() {
    let h = harness(FolderEngine::new("Clip.webm", &[("Clip.mp4", b"video")]));
    let mut options = AddOptions::new(h.path.clone());
    options.media_format = Some(MediaFormat::Mp4);
    let id = h.queue.add(youtube(), options).await.unwrap();
    assert_eq!(h.db.get_download(id).unwrap().unwrap().filename, "Clip.mp4");

    // Paused before it runs, then resumed: the next start reads the stored record.
    h.queue.pause(id).await.unwrap();
    wait_for_state(&h.db, id, DownloadState::Paused).await;
    h.queue.resume(id).await.unwrap();
    wait_for_state(&h.db, id, DownloadState::Completed).await;
    let formats = h.media.formats.lock().unwrap().clone();
    assert!(!formats.is_empty());
    assert!(
        formats
            .iter()
            .all(|format| *format == Some(MediaFormat::Mp4)),
        "{formats:?}"
    );
    assert_eq!(std::fs::read(h.path.join("Clip.mp4")).unwrap(), b"video");
}

#[tokio::test(start_paused = true)]
async fn a_format_needs_a_page_to_capture() {
    let h = harness(FolderEngine::new("x", &[("x", b"x")]));
    let mut options = AddOptions::new(h.path.clone());
    options.media_format = Some(MediaFormat::Mp3);
    let magnet =
        Url::parse("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567").unwrap();
    let error = h.queue.add(magnet, options).await.unwrap_err();
    assert!(matches!(error, QueueError::InvalidUrl(_)), "{error}");
    assert!(h.db.list_downloads().unwrap().is_empty());
}
