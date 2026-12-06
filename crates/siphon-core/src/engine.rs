use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use url::Url;

use crate::retry::EngineError;
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineCapabilities {
    pub ranges: bool,
    pub resume: bool,
    pub hash: bool,
    pub p2p: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    Progress {
        downloaded_bytes: u64,
        active_connections: u16,
    },
    /// Bytes sent to other peers so far (torrents).
    Uploaded {
        uploaded_bytes: u64,
    },
    /// Size learned after starting (magnet metadata, media formats).
    Metadata {
        total_bytes: Option<u64>,
    },
    State(DownloadState),
    Chunks(Vec<Chunk>),
    Error(EngineError),
}

pub type ProgressListener = Arc<dyn Fn(EngineEvent) + Send + Sync>;

#[derive(Debug, Clone)]
pub enum DownloadControl {
    Pause,
    Cancel,
    UpdateUrl(Url),
}

/// Cloneable control channel of a running download, kept by the queue.
#[derive(Clone, Debug)]
pub struct DownloadControlHandle {
    control: watch::Sender<Option<DownloadControl>>,
}

impl DownloadControlHandle {
    pub fn pause(&self) {
        let _ = self.control.send(Some(DownloadControl::Pause));
    }

    pub fn cancel(&self) {
        let _ = self.control.send(Some(DownloadControl::Cancel));
    }

    pub fn update_url(&self, url: Url) {
        let _ = self.control.send(Some(DownloadControl::UpdateUrl(url)));
    }
}

#[derive(Debug, Clone)]
pub struct DownloadOutcome {
    pub downloaded_bytes: u64,
    pub state: DownloadState,
    pub resume: Option<ResumeState>,
    pub stats: EngineStats,
}

#[derive(Debug)]
pub struct DownloadHandle {
    control: watch::Sender<Option<DownloadControl>>,
    join: JoinHandle<Result<DownloadOutcome, EngineError>>,
}

impl DownloadHandle {
    pub fn new(
        control: watch::Sender<Option<DownloadControl>>,
        join: JoinHandle<Result<DownloadOutcome, EngineError>>,
    ) -> Self {
        Self { control, join }
    }

    pub fn control(&self) -> DownloadControlHandle {
        DownloadControlHandle {
            control: self.control.clone(),
        }
    }

    pub fn pause(&self) {
        let _ = self.control.send(Some(DownloadControl::Pause));
    }

    pub fn cancel(&self) {
        let _ = self.control.send(Some(DownloadControl::Cancel));
    }

    pub fn update_url(&self, url: Url) {
        let _ = self.control.send(Some(DownloadControl::UpdateUrl(url)));
    }

    pub async fn wait(self) -> Result<DownloadOutcome, EngineError> {
        match self.join.await {
            Ok(result) => result,
            Err(join_error) => Err(EngineError::new(
                crate::retry::ErrorKind::Network,
                format!("engine task failed: {join_error}"),
            )),
        }
    }
}

#[async_trait]
pub trait DownloadEngine: Send + Sync {
    fn capabilities(&self) -> EngineCapabilities;
    async fn probe(&self, url: &Url) -> Result<Probe, EngineError>;
    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError>;
}
