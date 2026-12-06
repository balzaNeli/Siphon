use std::time::{Duration, Instant};

use async_trait::async_trait;
use reqwest::header::RANGE;
use tokio::sync::watch;
use url::Url;

use crate::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities,
    EngineEvent, ProgressListener,
};
use crate::http::probe::probe;
use crate::retry::{classify_status, EngineError, ErrorKind};
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};
use crate::writer::FileWriter;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

pub struct HttpDownloadEngine {
    client: reqwest::Client,
}

impl HttpDownloadEngine {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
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
        let (control, control_rx) = watch::channel(DownloadControl::Pause);
        let client = self.client.clone();
        let join =
            tokio::spawn(
                async move { run_single_stream(client, task, listener, control_rx).await },
            );
        Ok(DownloadHandle::new(control, join))
    }
}

async fn run_single_stream(
    client: reqwest::Client,
    task: DownloadTask,
    listener: ProgressListener,
    mut control: watch::Receiver<DownloadControl>,
) -> Result<DownloadOutcome, EngineError> {
    let DownloadTask { spec, resume } = task;
    let probed = probe(&client, &spec.url).await?;
    let path = spec.destination_dir.join(&spec.filename);

    let start_offset = resume
        .as_ref()
        .map(|state| state.chunks.iter().map(|chunk| chunk.downloaded).sum())
        .unwrap_or(0);
    let total = probed
        .total_bytes
        .or_else(|| resume.as_ref().map(|state| state.total_bytes));

    let writer = FileWriter::create(&path, total)?;
    listener(EngineEvent::State(DownloadState::Downloading));

    let mut request = client.get(probed.final_url.clone());
    if start_offset > 0 {
        request = request.header(RANGE, format!("bytes={start_offset}-"));
    }
    let mut response = request.send().await.map_err(network_error)?;
    if !response.status().is_success() {
        return Err(EngineError::new(
            classify_status(response.status().as_u16()),
            format!("download failed with HTTP {}", response.status()),
        ));
    }

    let mut downloaded = start_offset;
    let mut last_emit = Instant::now();
    loop {
        tokio::select! {
            changed = control.changed() => {
                if changed.is_ok() {
                    let action = control.borrow_and_update().clone();
                    if matches!(action, DownloadControl::Pause | DownloadControl::Cancel) {
                        listener(EngineEvent::Progress { downloaded_bytes: downloaded, active_connections: 0 });
                        let state = if matches!(action, DownloadControl::Pause) { DownloadState::Paused } else { DownloadState::Cancelled };
                        listener(EngineEvent::State(state));
                        let resume = if matches!(action, DownloadControl::Pause) {
                            Some(ResumeState {
                                total_bytes: total.unwrap_or(downloaded),
                                etag: probed.etag.clone(),
                                last_modified: probed.last_modified.clone(),
                                chunks: vec![Chunk { index: 0, start: 0, end: downloaded, downloaded }],
                            })
                        } else {
                            None
                        };
                        return Ok(DownloadOutcome { downloaded_bytes: downloaded, state, resume, stats: EngineStats::default() });
                    }
                }
            }
            chunk = response.chunk() => {
                match chunk {
                    Ok(Some(bytes)) => {
                        writer.write_at(downloaded, &bytes)?;
                        downloaded += bytes.len() as u64;
                        if last_emit.elapsed() >= PROGRESS_INTERVAL {
                            listener(EngineEvent::Progress { downloaded_bytes: downloaded, active_connections: 1 });
                            last_emit = Instant::now();
                        }
                    }
                    Ok(None) => break,
                    Err(error) => return Err(network_error(error)),
                }
            }
        }
    }

    writer.finish()?;
    listener(EngineEvent::Progress {
        downloaded_bytes: downloaded,
        active_connections: 0,
    });
    listener(EngineEvent::State(DownloadState::Completed));
    Ok(DownloadOutcome {
        downloaded_bytes: downloaded,
        state: DownloadState::Completed,
        resume: None,
        stats: EngineStats::default(),
    })
}

fn network_error(error: reqwest::Error) -> EngineError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    EngineError::new(kind, error.to_string())
}
