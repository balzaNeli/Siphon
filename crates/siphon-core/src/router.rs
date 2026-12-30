//! Picks the engine of each download: HTTP is always there, torrent and media engines are
//! optional and plug in behind the same `DownloadEngine` contract.

use std::collections::HashMap;
use std::sync::Arc;

use url::Url;

use crate::engine::{DownloadEngine, DownloadHandle, ProgressListener};
use crate::protocol::{detect_protocol, Protocol, SourceKind};
use crate::retry::{EngineError, ErrorKind};
use crate::types::{DownloadTask, Probe};

#[derive(Clone)]
pub struct EngineRouter {
    engines: HashMap<Protocol, Arc<dyn DownloadEngine>>,
}

impl EngineRouter {
    pub fn new(http: Arc<dyn DownloadEngine>) -> Self {
        Self {
            engines: HashMap::from([(Protocol::Http, http)]),
        }
    }

    /// Registers (or replaces) the engine that runs `protocol` downloads.
    pub fn with(mut self, protocol: Protocol, engine: Arc<dyn DownloadEngine>) -> Self {
        self.engines.insert(protocol, engine);
        self
    }

    pub fn available(&self, protocol: Protocol) -> bool {
        self.engines.contains_key(&protocol)
    }

    pub fn engine(&self, protocol: Protocol) -> Result<&Arc<dyn DownloadEngine>, EngineError> {
        self.engines.get(&protocol).ok_or_else(|| {
            EngineError::new(
                ErrorKind::Unsupported,
                format!(
                    "downloads {} não estão disponíveis nesta instalação",
                    label(protocol)
                ),
            )
        })
    }

    /// Finds out what `url` is and which engine will download it. In automatic mode a
    /// web page (HTML) is offered to the media engine first, so pasting a video page
    /// captures the video instead of saving the page.
    pub async fn probe(&self, url: &Url, kind: SourceKind) -> Result<Probe, EngineError> {
        let protocol = match kind {
            SourceKind::Media => Protocol::Media,
            SourceKind::Auto => detect_protocol(url),
        };
        let probe = self.probe_with(protocol, url).await?;
        let page = kind == SourceKind::Auto && protocol == Protocol::Http && is_html(&probe);
        if page && self.available(Protocol::Media) {
            // A page the media engine does not recognize is still downloaded as a file.
            match self.probe_with(Protocol::Media, url).await {
                Err(error) if error.kind == ErrorKind::UnsupportedUrl => {}
                result => return result,
            }
        }
        Ok(probe)
    }

    pub async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        self.engine(task.spec.protocol)?.start(task, listener).await
    }

    async fn probe_with(&self, protocol: Protocol, url: &Url) -> Result<Probe, EngineError> {
        let mut probe = self.engine(protocol)?.probe(url).await?;
        probe.protocol = protocol;
        Ok(probe)
    }
}

impl<E: DownloadEngine + 'static> From<Arc<E>> for EngineRouter {
    fn from(http: Arc<E>) -> Self {
        Self::new(http)
    }
}

fn is_html(probe: &Probe) -> bool {
    probe.content_type.as_deref().is_some_and(|content_type| {
        let essence = content_type.split(';').next().unwrap_or_default().trim();
        essence.eq_ignore_ascii_case("text/html")
            || essence.eq_ignore_ascii_case("application/xhtml+xml")
    })
}

fn label(protocol: Protocol) -> &'static str {
    match protocol {
        Protocol::Http => "HTTP",
        Protocol::Torrent => "BitTorrent",
        Protocol::Media => "de mídia",
    }
}
