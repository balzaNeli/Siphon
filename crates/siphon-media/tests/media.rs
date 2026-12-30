//! The media engine against a simulated yt-dlp on Windows and Unix.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use siphon_core::engine::{DownloadEngine, EngineEvent, ProgressListener};
use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::{MediaFormat, Protocol};
use siphon_core::retry::ErrorKind;
use siphon_core::state::DownloadState;
use siphon_core::types::{DownloadSpec, DownloadTask};
use siphon_media::{MediaEngine, ToolPaths};
use url::Url;
use uuid::Uuid;

fn fake() -> PathBuf {
    // Keep the fixture out of the production binaries and under Cargo's target directory.
    static FIXTURE: OnceLock<PathBuf> = OnceLock::new();
    FIXTURE
        .get_or_init(|| {
            let executable = std::env::current_exe()
                .unwrap()
                .with_file_name(format!("fake_yt_dlp{}", std::env::consts::EXE_SUFFIX));
            let status = std::process::Command::new("rustc")
                .args(["--edition=2021", "tests/fixtures/fake_yt_dlp.rs", "-o"])
                .arg(&executable)
                .status()
                .unwrap();
            assert!(status.success(), "could not compile yt-dlp fixture");
            executable
        })
        .clone()
}

fn engine() -> MediaEngine {
    MediaEngine::new(ToolPaths {
        yt_dlp: Some(fake()),
        ffmpeg: None,
    })
}

fn url(case: &str) -> Url {
    Url::parse(&format!("https://media.test/watch/{case}")).unwrap()
}

fn task(case: &str, dir: &Path) -> DownloadTask {
    task_as(case, dir, None)
}

fn task_as(case: &str, dir: &Path, media_format: Option<MediaFormat>) -> DownloadTask {
    DownloadTask {
        spec: DownloadSpec {
            id: Uuid::new_v4(),
            url: url(case),
            destination_dir: dir.to_path_buf(),
            filename: "Clip.mp4.part".into(),
            connections: 0,
            protocol: Protocol::Media,
            media_format,
        },
        resume: None,
    }
}

fn recorder() -> (ProgressListener, Arc<Mutex<Vec<EngineEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    (
        Arc::new(move |event| sink.lock().unwrap().push(event)),
        events,
    )
}

#[tokio::test]
async fn probes_title_size_and_a_safe_name() {
    let probe = engine().probe(&url("video")).await.unwrap();
    assert_eq!(probe.protocol, Protocol::Media);
    assert_eq!(probe.filename.as_deref(), Some("Clip one-two.mp4"));
    assert_eq!(probe.total_bytes, Some(1000));
}

#[tokio::test]
async fn probe_failures_are_classified() {
    let engine = engine();
    assert_eq!(
        engine.probe(&url("missing")).await.unwrap_err().kind,
        ErrorKind::NotFound
    );
    assert_eq!(
        engine.probe(&url("unsupported")).await.unwrap_err().kind,
        ErrorKind::UnsupportedUrl
    );
    let playlist = engine.probe(&url("playlist")).await.unwrap_err();
    assert!(
        playlist.message.contains("playlists"),
        "{}",
        playlist.message
    );
}

#[tokio::test]
async fn captures_both_streams_and_reports_their_sum() {
    let out = tempfile::tempdir().unwrap();
    let (listener, events) = recorder();

    let outcome = engine()
        .start(task("video", out.path()), listener)
        .await
        .unwrap()
        .wait()
        .await
        .unwrap();

    assert_eq!(outcome.state, DownloadState::Completed);
    assert_eq!(outcome.downloaded_bytes, 1000);
    let folder = out.path().join("Clip.mp4.part");
    let files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files, vec!["Clip one-two.mp4"]);
    let events = events.lock().unwrap();
    assert!(events.contains(&EngineEvent::Progress {
        downloaded_bytes: 700,
        active_connections: 1
    }));
    assert!(events.contains(&EngineEvent::Metadata {
        total_bytes: Some(1000)
    }));
}

#[tokio::test]
async fn pause_stops_the_process_and_the_next_run_continues() {
    let out = tempfile::tempdir().unwrap();
    let engine = engine();
    let (listener, events) = recorder();
    let handle = engine
        .start(task("slow", out.path()), listener)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !events.lock().unwrap().iter().any(|event| {
            matches!(event, EngineEvent::Progress { downloaded_bytes, .. } if *downloaded_bytes >= 300)
        }) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("no progress");

    handle.pause();
    let paused = handle.wait().await.unwrap();
    assert_eq!(paused.state, DownloadState::Paused);
    let part = out.path().join("Clip.mp4.part/video.f1.mp4.part");
    let kept = std::fs::metadata(&part).unwrap().len();
    assert!((300..600).contains(&kept), "partial stream kept: {kept}");

    let (listener, events) = recorder();
    let resumed = engine
        .start(task("slow", out.path()), listener)
        .await
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert_eq!(resumed.state, DownloadState::Completed);
    let first = events.lock().unwrap().iter().find_map(|event| match event {
        EngineEvent::Progress {
            downloaded_bytes, ..
        } => Some(*downloaded_bytes),
        _ => None,
    });
    assert_eq!(first, Some(kept + 100), "continued from the partial file");
}

#[tokio::test]
async fn cancel_stops_the_process() {
    let out = tempfile::tempdir().unwrap();
    let (listener, _) = recorder();
    let handle = engine()
        .start(task("slow", out.path()), listener)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;
    handle.cancel();
    let outcome = tokio::time::timeout(Duration::from_secs(5), handle.wait())
        .await
        .expect("cancel hung")
        .unwrap();
    assert_eq!(outcome.state, DownloadState::Cancelled);
}

#[tokio::test]
async fn network_failures_can_be_retried() {
    let out = tempfile::tempdir().unwrap();
    let (listener, _) = recorder();
    let error = engine()
        .start(task("flaky", out.path()), listener)
        .await
        .unwrap()
        .wait()
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Network);
    assert!(error.message.contains("Connection reset"));
}

#[tokio::test]
async fn passes_the_speed_limit_and_reports_tool_versions() {
    let out = tempfile::tempdir().unwrap();
    let log = out.path().join("args.log");
    let engine = MediaEngine::new(ToolPaths {
        yt_dlp: Some(fake()),
        ffmpeg: Some(PathBuf::from("/definitely/not/here/ffmpeg")),
    })
    .with_limiter(Arc::new(SpeedLimiter::new(Some(250_000))));
    let (listener, _) = recorder();
    engine
        .start(task("video", out.path()), listener)
        .await
        .unwrap()
        .wait()
        .await
        .unwrap();
    let logged = std::fs::read_to_string(&log).unwrap();
    assert!(logged.contains("--limit-rate 250000"), "{logged}");
    assert!(
        logged.contains("-f b "),
        "no FFmpeg: single-file format: {logged}"
    );

    let status = engine.status().await;
    let yt_dlp = status.yt_dlp.expect("fake yt-dlp found");
    assert_eq!(yt_dlp.version.as_deref(), Some("2099.01.01-fake"));
}

#[tokio::test]
async fn a_missing_yt_dlp_is_reported_on_probe_and_start() {
    let engine = MediaEngine::new(ToolPaths {
        yt_dlp: Some(PathBuf::from("/definitely/not/here/yt-dlp")),
        ffmpeg: None,
    });
    assert_eq!(
        engine.probe(&url("video")).await.unwrap_err().kind,
        ErrorKind::Unsupported
    );
    let out = tempfile::tempdir().unwrap();
    let (listener, _) = recorder();
    let error = engine
        .start(task("video", out.path()), listener)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(engine.status().await.yt_dlp.is_none());
}

#[tokio::test]
async fn mp3_without_ffmpeg_fails_before_touching_disk() {
    let out = tempfile::tempdir().unwrap();
    let (listener, _) = recorder();
    // An explicit path that does not exist: FFmpeg on this machine's PATH is ignored.
    let engine = MediaEngine::new(ToolPaths {
        yt_dlp: Some(fake()),
        ffmpeg: Some(PathBuf::from("/definitely/not/here/ffmpeg")),
    });
    let error = engine
        .start(
            task_as("video", out.path(), Some(MediaFormat::Mp3)),
            listener,
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(error.message.contains("FFmpeg"), "{}", error.message);
    assert!(!out.path().join("Clip.mp4.part").exists());
}
