use std::sync::Arc;

use async_trait::async_trait;
use librqbit::Session;
use siphon_core::engine::{DownloadEngine, DownloadHandle, EngineCapabilities, ProgressListener};
use siphon_core::limiter::SpeedLimiter;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::types::{DownloadTask, Probe};
use tokio::sync::{watch, OnceCell};
use url::Url;

use crate::config::TorrentConfig;
use crate::source::{describe, load, TorrentSource};
use crate::transfer::{run, Transfer};

/// Downloads magnets and `.torrent` files through one shared librqbit session, created
/// the first time a torrent starts.
pub struct TorrentEngine {
    config: TorrentConfig,
    client: reqwest::Client,
    limiter: Option<Arc<SpeedLimiter>>,
    session: OnceCell<Arc<Session>>,
}

impl TorrentEngine {
    pub fn new(config: TorrentConfig, client: reqwest::Client) -> Self {
        Self {
            config,
            client,
            limiter: None,
            session: OnceCell::new(),
        }
    }

    /// Follows the global speed limit (applied to the whole session).
    pub fn with_limiter(mut self, limiter: Arc<SpeedLimiter>) -> Self {
        self.limiter = Some(limiter);
        self
    }

    async fn session(&self) -> Result<Arc<Session>, EngineError> {
        self.session
            .get_or_try_init(|| async {
                // The session's default folder is never used: every torrent gets its own.
                let default_folder = std::env::temp_dir();
                Session::new_with_opts(default_folder, self.config.session_options())
                    .await
                    .map_err(|error| {
                        EngineError::new(
                            ErrorKind::Unsupported,
                            format!("BitTorrent indisponível: {error:#}"),
                        )
                    })
            })
            .await
            .cloned()
    }
}

#[async_trait]
impl DownloadEngine for TorrentEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: false,
            resume: true,
            hash: false,
            p2p: true,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        let source = TorrentSource::from_url(url)?;
        let info = describe(&load(&self.client, &source).await?)?;
        Ok(Probe {
            final_url: url.clone(),
            filename: Some(info.name),
            total_bytes: info.total_bytes,
            supports_ranges: false,
            etag: None,
            last_modified: None,
            content_type: None,
            protocol: siphon_core::protocol::Protocol::Torrent,
        })
    }

    /// Fetches the metainfo and opens the session here, so failures that a retry can
    /// fix (network, session) go through the queue's retries; the swarm itself runs in
    /// the returned task.
    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        let source = TorrentSource::from_url(&task.spec.url)?;
        let loaded = load(&self.client, &source).await?;
        let session = self.session().await?;
        let (control, receiver) = watch::channel(None);
        let transfer = Transfer {
            session,
            loaded,
            folder: task.spec.destination_dir.join(&task.spec.filename),
            peers: self.config.extra_peers.clone(),
            poll_interval: self.config.poll_interval,
            limiter: self.limiter.clone(),
        };
        let join = tokio::spawn(run(transfer, listener, receiver));
        Ok(DownloadHandle::new(control, join))
    }
}
