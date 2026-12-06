//! Torrent and media downloads go through the same queue as HTTP ones.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use siphon_core::hash::HashAlgorithm;
use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::{Protocol, SourceKind};
use siphon_core::router::EngineRouter;
use siphon_core::state::DownloadState;
use siphon_queue::manager::{AddOptions, QueueConfig, QueueError, QueueManager};
use siphon_store::db::Database;
use support::{FakeEngine, FolderEngine};
use url::Url;
use uuid::Uuid;

const MAGNET: &str = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=pack";

struct Harness {
    queue: Arc<QueueManager>,
    db: Arc<Database>,
    _dir: tempfile::TempDir,
    path: std::path::PathBuf,
}

fn harness(torrent: FolderEngine, media: FolderEngine) -> Harness {
    let router = EngineRouter::new(Arc::new(FakeEngine::new(vec![1u8; 2048])))
        .with(Protocol::Torrent, Arc::new(torrent))
        .with(Protocol::Media, Arc::new(media));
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
        _dir: dir,
        path,
    }
}

fn single(name: &str, file: &str) -> FolderEngine {
    FolderEngine::new(name, &[(file, b"movie-bytes")])
}

async fn tick(times: usize, step_ms: u64) {
    for _ in 0..times {
        tokio::time::advance(Duration::from_millis(step_ms)).await;
        tokio::task::yield_now().await;
    }
}

async fn wait_for_state(db: &Database, id: Uuid, state: DownloadState) {
    for _ in 0..200 {
        if db.get_download(id).unwrap().map(|record| record.state) == Some(state) {
            return;
        }
        tick(1, 50).await;
    }
    panic!(
        "download never reached {state}: {:?}",
        db.get_download(id).unwrap()
    );
}

fn entries(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(start_paused = true)]
async fn a_single_file_torrent_ends_as_that_file() {
    let h = harness(single("pack", "movie.mkv"), single("v", "v.mp4"));
    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();
    let added = h.db.get_download(id).unwrap().unwrap();
    assert_eq!(added.protocol, Protocol::Torrent);
    assert_eq!(added.category, "torrents");
    assert_eq!(
        added.size_bytes, None,
        "a magnet's size is unknown until it starts"
    );

    wait_for_state(&h.db, id, DownloadState::Completed).await;

    let record = h.db.get_download(id).unwrap().unwrap();
    assert_eq!(record.filename, "movie.mkv");
    assert_eq!(record.size_bytes, Some(11));
    assert_eq!(entries(&h.path), vec!["movie.mkv"]);
    assert_eq!(
        std::fs::read(h.path.join("movie.mkv")).unwrap(),
        b"movie-bytes"
    );
}

#[tokio::test(start_paused = true)]
async fn a_multi_file_torrent_ends_as_a_folder() {
    let torrent = FolderEngine::new("pack", &[("a.bin", b"aaaa"), ("sub/b.txt", b"bb")]);
    let h = harness(torrent, single("v", "v.mp4"));
    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();

    wait_for_state(&h.db, id, DownloadState::Completed).await;

    assert_eq!(h.db.get_download(id).unwrap().unwrap().filename, "pack");
    assert_eq!(entries(&h.path), vec!["pack"]);
    assert_eq!(std::fs::read(h.path.join("pack/sub/b.txt")).unwrap(), b"bb");
}

#[tokio::test(start_paused = true)]
async fn media_capture_is_chosen_explicitly_and_filed_under_streams() {
    let h = harness(single("pack", "x"), single("Clip", "Clip.webm"));
    let mut options = AddOptions::new(h.path.clone());
    options.kind = SourceKind::Media;
    let id = h
        .queue
        .add(
            Url::parse("https://video.example/watch?v=1").unwrap(),
            options,
        )
        .await
        .unwrap();

    wait_for_state(&h.db, id, DownloadState::Completed).await;

    let record = h.db.get_download(id).unwrap().unwrap();
    assert_eq!(record.protocol, Protocol::Media);
    assert_eq!(record.category, "streams");
    assert_eq!(record.filename, "Clip.webm");
    assert_eq!(entries(&h.path), vec!["Clip.webm"]);
}

#[tokio::test(start_paused = true)]
async fn cancelling_a_torrent_deletes_its_working_folder() {
    let torrent = FolderEngine::new("pack", &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
    let h = harness(torrent, single("v", "v.mp4"));
    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();
    wait_for_state(&h.db, id, DownloadState::Downloading).await;
    tick(1, 60).await;
    assert_eq!(entries(&h.path), vec!["pack.part"]);

    h.queue.cancel(id).await.unwrap();
    wait_for_state(&h.db, id, DownloadState::Cancelled).await;

    assert!(entries(&h.path).is_empty(), "{:?}", entries(&h.path));
}

#[tokio::test(start_paused = true)]
async fn paused_torrents_keep_their_working_folder_and_finish_on_resume() {
    let torrent = FolderEngine::new("pack", &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
    let h = harness(torrent, single("v", "v.mp4"));
    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();
    wait_for_state(&h.db, id, DownloadState::Downloading).await;

    h.queue.pause(id).await.unwrap();
    wait_for_state(&h.db, id, DownloadState::Paused).await;
    assert_eq!(entries(&h.path), vec!["pack.part"]);

    h.queue.resume(id).await.unwrap();
    wait_for_state(&h.db, id, DownloadState::Completed).await;
    assert_eq!(entries(&h.path), vec!["pack"]);
}

#[tokio::test(start_paused = true)]
async fn removing_a_finished_torrent_can_delete_its_folder() {
    let torrent = FolderEngine::new("pack", &[("a", b"1"), ("b", b"2")]);
    let h = harness(torrent, single("v", "v.mp4"));
    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();
    wait_for_state(&h.db, id, DownloadState::Completed).await;

    h.queue.remove(id, true).await.unwrap();

    assert!(entries(&h.path).is_empty());
}

#[tokio::test(start_paused = true)]
async fn checksums_and_url_updates_are_http_only() {
    let h = harness(single("pack", "x.iso"), single("v", "v.mp4"));
    let mut options = AddOptions::new(h.path.clone());
    options.expected_hash = Some("0".repeat(64));
    options.hash_algo = Some(HashAlgorithm::Sha256);
    let error = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), options)
        .await
        .unwrap_err();
    assert!(matches!(error, QueueError::InvalidHash(_)), "{error:?}");

    let id = h
        .queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();
    let error = h
        .queue
        .update_url(id, Url::parse("https://example.com/x").unwrap())
        .await
        .unwrap_err();
    assert!(matches!(error, QueueError::InvalidState(_)), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn unsupported_schemes_are_rejected() {
    let h = harness(single("pack", "x"), single("v", "v.mp4"));
    for text in ["ftp://example.com/a.zip", "file:///etc/passwd"] {
        let error = h
            .queue
            .add(Url::parse(text).unwrap(), AddOptions::new(h.path.clone()))
            .await
            .unwrap_err();
        assert!(
            matches!(error, QueueError::InvalidUrl(_)),
            "{text}: {error:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn telemetry_reports_upload_speed() {
    // Enough files to span several telemetry ticks.
    let names: Vec<String> = (0..12).map(|index| format!("f{index}")).collect();
    let files: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), &[7u8; 4000][..]))
        .collect();
    let torrent = FolderEngine::new("pack", &files);
    let h = harness(torrent, single("v", "v.mp4"));
    let mut telemetry = h.queue.subscribe_telemetry();
    h.queue
        .add(Url::parse(MAGNET).unwrap(), AddOptions::new(h.path.clone()))
        .await
        .unwrap();

    let mut saw_upload = false;
    for _ in 0..40 {
        tick(1, 50).await;
        while let Ok(batch) = telemetry.try_recv() {
            saw_upload |= batch.totals.up_bps > 0;
        }
    }
    assert!(saw_upload, "upload speed never reported");
}
