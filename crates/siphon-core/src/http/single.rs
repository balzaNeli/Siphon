//! One sequential connection: used when the server cannot serve ranges, the size is
//! unknown, or only one connection was asked for.

use std::sync::Arc;
use std::time::Instant;

use reqwest::header::{IF_RANGE, RANGE};
use tokio::sync::watch;

use crate::engine::{DownloadControl, DownloadOutcome, EngineEvent, ProgressListener};
use crate::http::common::{
    await_new_url, check_partial, flush_buffer, if_range_validator, is_auth_status, is_cancel,
    is_stop, retry_delay, BACKOFF_BASE, BACKOFF_CAP, IO_BUFFER_SIZE, PROGRESS_INTERVAL,
};
use crate::limiter::SpeedLimiter;
use crate::retry::{classify_status, Backoff, EngineError, ErrorKind};
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, EngineStats, Probe};
use crate::writer::FileWriter;

pub(crate) async fn run_single_stream(
    client: reqwest::Client,
    task: DownloadTask,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
    probed: Probe,
    limiter: Arc<SpeedLimiter>,
) -> Result<DownloadOutcome, EngineError> {
    let DownloadTask { spec, resume } = task;
    let path = spec.destination_dir.join(&spec.filename);

    let total = probed
        .total_bytes
        .or_else(|| resume.as_ref().map(|state| state.total_bytes));
    let start_offset = resume
        .as_ref()
        .and_then(|state| state.sequential_offset())
        .unwrap_or(0);

    let writer = Arc::new(if resume.is_some() {
        FileWriter::resume(&path, total)?
    } else {
        FileWriter::create(&path, total)?
    });
    listener(EngineEvent::State(DownloadState::Downloading));

    let mut validator = if_range_validator(probed.etag.as_deref(), probed.last_modified.as_deref());
    let mut downloaded = start_offset;
    let mut retries = 0u32;
    let mut backoff = Backoff::new(BACKOFF_BASE, BACKOFF_CAP);
    let mut current_url = probed.final_url.clone();
    // Reused across retries: one allocation for the whole download.
    let mut buffer: Vec<u8> = Vec::with_capacity(IO_BUFFER_SIZE);

    'request: loop {
        // Without range support a broken stream can only be fetched again from the start.
        if !probed.supports_ranges && downloaded > 0 {
            writer.truncate_async(0).await?;
            downloaded = 0;
            listener(EngineEvent::Progress {
                downloaded_bytes: 0,
                active_connections: 1,
            });
        }
        if total.is_some_and(|total| downloaded >= total) {
            break 'request;
        }

        let mut request = client.get(current_url.clone());
        if downloaded > 0 {
            request = request.header(RANGE, format!("bytes={downloaded}-"));
            if let Some(validator) = &validator {
                request = request.header(IF_RANGE, validator.clone());
            }
        }
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(_) => {
                retry_delay(&mut retries, &mut backoff).await?;
                continue 'request;
            }
        };

        let status = response.status();
        if is_auth_status(status.as_u16()) {
            listener(EngineEvent::State(DownloadState::AwaitingUrl));
            match await_new_url(
                &client,
                &mut control,
                total,
                probed.etag.as_deref(),
                &listener,
            )
            .await?
            {
                Some(new_probe) => {
                    current_url = new_probe.final_url;
                    validator = if_range_validator(
                        new_probe.etag.as_deref(),
                        new_probe.last_modified.as_deref(),
                    );
                    continue 'request;
                }
                None => {
                    return Ok(stop_single(
                        downloaded, total, &probed, retries, &control, &listener,
                    ));
                }
            }
        }
        if status.is_server_error() || status.as_u16() == 408 {
            retry_delay(&mut retries, &mut backoff).await?;
            continue 'request;
        }
        if !status.is_success() {
            return Err(EngineError::new(
                classify_status(status.as_u16()),
                format!("download failed with HTTP {status}"),
            ));
        }
        if downloaded > 0 {
            if status == reqwest::StatusCode::OK {
                return Err(EngineError::new(
                    ErrorKind::ResourceChanged,
                    "server ignored range on resume",
                ));
            }
            check_partial(&response, downloaded, total)?;
        }

        let mut last_emit = Instant::now();
        loop {
            tokio::select! {
                changed = control.changed() => {
                    if changed.is_err() || is_stop(&control.borrow_and_update().clone()) {
                        flush_buffer(&writer, &mut downloaded, &mut buffer).await?;
                        return Ok(stop_single(downloaded, total, &probed, retries, &control, &listener));
                    }
                }
                chunk = response.chunk() => {
                    match chunk {
                        Ok(Some(bytes)) => {
                            let len = bytes.len() as u64;
                            limiter.acquire(len).await;
                            if buffer.len() + bytes.len() > IO_BUFFER_SIZE {
                                flush_buffer(&writer, &mut downloaded, &mut buffer).await?;
                            }
                            buffer.extend_from_slice(&bytes);
                            if buffer.len() >= IO_BUFFER_SIZE {
                                flush_buffer(&writer, &mut downloaded, &mut buffer).await?;
                            }
                            if last_emit.elapsed() >= PROGRESS_INTERVAL {
                                listener(EngineEvent::Progress {
                                    downloaded_bytes: downloaded + buffer.len() as u64,
                                    active_connections: 1,
                                });
                                last_emit = Instant::now();
                            }
                        }
                        Ok(None) => {
                            flush_buffer(&writer, &mut downloaded, &mut buffer).await?;
                            if total.is_some_and(|expected| downloaded < expected) {
                                retry_delay(&mut retries, &mut backoff).await?;
                                continue 'request;
                            }
                            break 'request;
                        }
                        Err(_) => {
                            flush_buffer(&writer, &mut downloaded, &mut buffer).await?;
                            retry_delay(&mut retries, &mut backoff).await?;
                            continue 'request;
                        }
                    }
                }
            }
        }
    }

    if total.is_none() {
        writer.truncate_async(downloaded).await?;
    }
    writer.sync_async().await?;
    listener(EngineEvent::Progress {
        downloaded_bytes: downloaded,
        active_connections: 0,
    });
    listener(EngineEvent::State(DownloadState::Completed));
    Ok(DownloadOutcome {
        downloaded_bytes: downloaded,
        state: DownloadState::Completed,
        resume: None,
        stats: EngineStats { steals: 0, retries },
    })
}

fn stop_single(
    downloaded: u64,
    total: Option<u64>,
    probed: &Probe,
    retries: u32,
    control: &watch::Receiver<Option<DownloadControl>>,
    listener: &ProgressListener,
) -> DownloadOutcome {
    let cancelled = is_cancel(control);
    let state = if cancelled {
        DownloadState::Cancelled
    } else {
        DownloadState::Paused
    };
    listener(EngineEvent::Progress {
        downloaded_bytes: downloaded,
        active_connections: 0,
    });
    let resume = if cancelled {
        None
    } else {
        // The chunk spans the whole file so the missing tail stays visible to any resume path.
        let end = total.unwrap_or(downloaded).max(downloaded);
        let chunk = Chunk {
            index: 0,
            start: 0,
            end,
            downloaded,
        };
        listener(EngineEvent::Chunks(vec![chunk.clone()]));
        Some(crate::types::ResumeState {
            total_bytes: end,
            etag: probed.etag.clone(),
            last_modified: probed.last_modified.clone(),
            chunks: vec![chunk],
        })
    };
    listener(EngineEvent::State(state));
    DownloadOutcome {
        downloaded_bytes: downloaded,
        state,
        resume,
        stats: EngineStats { steals: 0, retries },
    }
}
