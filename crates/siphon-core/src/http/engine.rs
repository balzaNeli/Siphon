use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::watch;
use url::Url;

use crate::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, EngineCapabilities, ProgressListener,
};
use crate::http::default_client;
use crate::http::multi::{run_multi, MultiParams};
use crate::http::probe::probe;
use crate::http::resume::validate_resume;
use crate::http::single::run_single_stream;
use crate::limiter::SpeedLimiter;
use crate::retry::EngineError;
use crate::types::{DownloadTask, Probe};

pub struct HttpDownloadEngine {
    client: reqwest::Client,
    connections: u16,
    min_chunk: u64,
    limiter: Arc<SpeedLimiter>,
}

impl HttpDownloadEngine {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            connections: 8,
            // Half a MiB: a slow tail can still be split (needs 2x min) while the
            // fast connections finish the rest of the file.
            min_chunk: 512 * 1024,
            limiter: Arc::new(SpeedLimiter::new(None)),
        }
    }

    pub fn with_config(connections: u16, min_chunk: u64) -> Self {
        Self::new(default_client())
            .with_connections(connections)
            .with_min_chunk(min_chunk)
    }

    pub fn with_limiter(mut self, limiter: Arc<SpeedLimiter>) -> Self {
        self.limiter = limiter;
        self
    }

    /// Default connection count, used when a task does not ask for one.
    pub fn with_connections(mut self, connections: u16) -> Self {
        self.connections = connections.max(1);
        self
    }

    pub fn with_min_chunk(mut self, min_chunk: u64) -> Self {
        self.min_chunk = min_chunk.max(1);
        self
    }
}

#[async_trait]
impl DownloadEngine for HttpDownloadEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: true,
            resume: true,
            hash: true,
            p2p: false,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        probe(&self.client, url).await
    }

    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        let probed = probe(&self.client, &task.spec.url).await?;
        if let Some(resume) = &task.resume {
            validate_resume(&self.client, &probed, resume).await?;
        }

        let connections = if task.spec.connections > 0 {
            task.spec.connections
        } else {
            self.connections
        };
        let total = probed
            .total_bytes
            .or_else(|| task.resume.as_ref().map(|state| state.total_bytes));
        // Scattered chunks can only be finished by ranged requests, whatever the connection count.
        let scattered = task
            .resume
            .as_ref()
            .is_some_and(|state| state.sequential_offset().is_none());
        let multi = probed.supports_ranges && total.is_some() && (connections > 1 || scattered);

        let (control, control_rx) = watch::channel(None::<DownloadControl>);
        let client = self.client.clone();
        let limiter = self.limiter.clone();
        let min_chunk = self.min_chunk;
        let join = tokio::spawn(async move {
            match total {
                Some(total) if multi => {
                    let params = MultiParams {
                        client,
                        connections,
                        min_chunk,
                        total,
                        limiter,
                    };
                    run_multi(params, task, listener, control_rx, probed).await
                }
                _ => run_single_stream(client, task, listener, control_rx, probed, limiter).await,
            }
        });
        Ok(DownloadHandle::new(control, join))
    }
}
