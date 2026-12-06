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
    pub(crate) fn new(
        control: watch::Sender<Option<DownloadControl>>,
        join: JoinHandle<Result<DownloadOutcome, EngineError>>,
    ) -> Self {
        Self { control, join }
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
