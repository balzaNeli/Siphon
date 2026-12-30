use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use siphon_core::engine::{
    DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities, ProgressListener,
};
use siphon_core::protocol::{Protocol, SourceKind};
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::router::EngineRouter;
use siphon_core::state::DownloadState;
use siphon_core::types::{DownloadSpec, DownloadTask, EngineStats, Probe};
use tokio::sync::watch;
use url::Url;
use uuid::Uuid;

/// Answers probes with a fixed result and counts how often it was used.
struct StubEngine {
    protocol: Protocol,
    content_type: Option<&'static str>,
    failure: Option<ErrorKind>,
    probes: AtomicU32,
    starts: AtomicU32,
}

impl StubEngine {
    fn new(protocol: Protocol) -> Arc<Self> {
        Self::build(protocol, None, None)
    }

    fn build(
        protocol: Protocol,
        content_type: Option<&'static str>,
        failure: Option<ErrorKind>,
    ) -> Arc<Self> {
        Arc::new(Self {
            protocol,
            content_type,
            failure,
            probes: AtomicU32::new(0),
            starts: AtomicU32::new(0),
        })
    }
}

#[async_trait]
impl DownloadEngine for StubEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: false,
            resume: true,
            hash: false,
            p2p: self.protocol == Protocol::Torrent,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        self.probes.fetch_add(1, Ordering::SeqCst);
        if let Some(kind) = self.failure {
            return Err(EngineError::new(kind, "probe failed"));
        }
        Ok(Probe {
            final_url: url.clone(),
            filename: Some(format!("{}.out", self.protocol)),
            total_bytes: Some(10),
            supports_ranges: false,
            etag: None,
            last_modified: None,
            content_type: self.content_type.map(str::to_string),
            // Deliberately wrong: the router owns the protocol of a probe.
            protocol: Protocol::Http,
        })
    }

    async fn start(
        &self,
        _task: DownloadTask,
        _listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        let (control, _) = watch::channel(None);
        let join = tokio::spawn(async {
            Ok(DownloadOutcome {
                downloaded_bytes: 10,
                state: DownloadState::Completed,
                resume: None,
                stats: EngineStats::default(),
            })
        });
        Ok(DownloadHandle::new(control, join))
    }
}

fn url(text: &str) -> Url {
    Url::parse(text).unwrap()
}

fn task(protocol: Protocol) -> DownloadTask {
    DownloadTask {
        spec: DownloadSpec {
            id: Uuid::new_v4(),
            url: url("https://example.com/x"),
            destination_dir: PathBuf::from("."),
            filename: "x.part".into(),
            connections: 1,
            protocol,
            media_format: None,
        },
        resume: None,
    }
}

#[tokio::test]
async fn routes_magnets_to_the_torrent_engine() {
    let http = StubEngine::new(Protocol::Http);
    let torrent = StubEngine::new(Protocol::Torrent);
    let router = EngineRouter::new(http.clone()).with(Protocol::Torrent, torrent.clone());

    let probe = router
        .probe(&url("magnet:?xt=urn:btih:abc"), SourceKind::Auto)
        .await
        .unwrap();

    assert_eq!(probe.protocol, Protocol::Torrent);
    assert_eq!(torrent.probes.load(Ordering::SeqCst), 1);
    assert_eq!(http.probes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn refuses_torrents_without_a_torrent_engine() {
    let router = EngineRouter::new(StubEngine::new(Protocol::Http));
    let error = router
        .probe(&url("magnet:?xt=urn:btih:abc"), SourceKind::Auto)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
}

#[tokio::test]
async fn html_pages_become_media_when_the_media_engine_recognizes_them() {
    let http = StubEngine::build(Protocol::Http, Some("text/html; charset=utf-8"), None);
    let media = StubEngine::new(Protocol::Media);
    let router = EngineRouter::new(http).with(Protocol::Media, media.clone());

    let probe = router
        .probe(&url("https://video.example/watch?v=1"), SourceKind::Auto)
        .await
        .unwrap();

    assert_eq!(probe.protocol, Protocol::Media);
    assert_eq!(probe.filename.as_deref(), Some("media.out"));
}

#[tokio::test]
async fn html_pages_stay_http_when_the_media_engine_declines() {
    let http = StubEngine::build(Protocol::Http, Some("text/html"), None);
    let media = StubEngine::build(Protocol::Media, None, Some(ErrorKind::UnsupportedUrl));
    let router = EngineRouter::new(http).with(Protocol::Media, media.clone());

    let probe = router
        .probe(&url("https://example.com/index.html"), SourceKind::Auto)
        .await
        .unwrap();

    assert_eq!(probe.protocol, Protocol::Http);
    assert_eq!(media.probes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn html_pages_propagate_tool_and_transport_failures() {
    for kind in [
        ErrorKind::Unsupported,
        ErrorKind::Network,
        ErrorKind::Timeout,
        ErrorKind::Permission,
    ] {
        let http = StubEngine::build(Protocol::Http, Some("application/xhtml+xml"), None);
        let media = StubEngine::build(Protocol::Media, None, Some(kind));
        let router = EngineRouter::new(http).with(Protocol::Media, media);
        let error = router
            .probe(&url("https://example.com/watch"), SourceKind::Auto)
            .await
            .unwrap_err();
        assert_eq!(error, EngineError::new(kind, "probe failed"));
    }
}

#[tokio::test]
async fn files_never_ask_the_media_engine() {
    let http = StubEngine::build(Protocol::Http, Some("application/zip"), None);
    let media = StubEngine::new(Protocol::Media);
    let router = EngineRouter::new(http).with(Protocol::Media, media.clone());

    let probe = router
        .probe(&url("https://example.com/a.zip"), SourceKind::Auto)
        .await
        .unwrap();

    assert_eq!(probe.protocol, Protocol::Http);
    assert_eq!(media.probes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn media_kind_uses_only_the_media_engine() {
    let http = StubEngine::new(Protocol::Http);
    let media = StubEngine::new(Protocol::Media);
    let router = EngineRouter::new(http.clone()).with(Protocol::Media, media);

    let probe = router
        .probe(&url("https://video.example/watch?v=1"), SourceKind::Media)
        .await
        .unwrap();

    assert_eq!(probe.protocol, Protocol::Media);
    assert_eq!(http.probes.load(Ordering::SeqCst), 0);

    let without_media = EngineRouter::new(StubEngine::new(Protocol::Http));
    let error = without_media
        .probe(&url("https://video.example/watch?v=1"), SourceKind::Media)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
}

#[tokio::test]
async fn starts_each_task_on_the_engine_of_its_protocol() {
    let http = StubEngine::new(Protocol::Http);
    let media = StubEngine::new(Protocol::Media);
    let router = EngineRouter::new(http.clone()).with(Protocol::Media, media.clone());
    let listener: ProgressListener = Arc::new(|_| {});

    router
        .start(task(Protocol::Media), listener.clone())
        .await
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert_eq!(media.starts.load(Ordering::SeqCst), 1);
    assert_eq!(http.starts.load(Ordering::SeqCst), 0);

    let error = router
        .start(task(Protocol::Torrent), listener)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
}
