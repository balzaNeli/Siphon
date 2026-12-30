//! Several ranged connections fed by the work-stealing [`ChunkScheduler`].

use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::{watch, Notify};
use tokio::task::JoinSet;

use crate::chunk::plan_initial;
use crate::engine::{DownloadControl, DownloadOutcome, EngineEvent, ProgressListener};
use crate::http::common::{
    await_new_url, if_range_validator, is_cancel, CHUNK_SNAPSHOT_INTERVAL, PROGRESS_INTERVAL,
};
use crate::http::worker::{worker, MultiShared, WorkerContext};
use crate::limiter::SpeedLimiter;
use crate::retry::{EngineError, ErrorKind};
use crate::scheduler::{ChunkScheduler, SchedulerConfig, WorkerId};
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, Probe, ResumeState};
use crate::writer::FileWriter;

pub(crate) struct MultiParams {
    pub client: reqwest::Client,
    pub connections: u16,
    pub min_chunk: u64,
    pub total: u64,
    pub limiter: Arc<SpeedLimiter>,
}

pub(crate) async fn run_multi(
    params: MultiParams,
    task: DownloadTask,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
    probed: Probe,
) -> Result<DownloadOutcome, EngineError> {
    let MultiParams {
        client,
        connections,
        min_chunk,
        total,
        limiter,
    } = params;
    let path = task.spec.destination_dir.join(&task.spec.filename);
    let resume = task.resume;

    let prefix = resume.as_ref().map(prefix_chunks).unwrap_or_default();
    let baseline: u64 = prefix.iter().map(|chunk| chunk.downloaded).sum();
    let ranges = match &resume {
        Some(state) => state.missing_ranges(),
        None => plan_initial(total, connections, min_chunk),
    };

    let writer = Arc::new(if resume.is_some() {
        FileWriter::resume(&path, Some(total))?
    } else {
        FileWriter::create(&path, Some(total))?
    });
    listener(EngineEvent::State(DownloadState::Downloading));

    let shared = Arc::new(MultiShared {
        scheduler: Mutex::new(ChunkScheduler::new(
            ranges,
            SchedulerConfig {
                min_chunk,
                ..Default::default()
            },
        )),
        notify: Notify::new(),
        downloaded: AtomicU64::new(baseline),
        active: AtomicU16::new(0),
        steals: AtomicU32::new(0),
        retries: AtomicU32::new(0),
    });

    let mut validator = if_range_validator(probed.etag.as_deref(), probed.last_modified.as_deref());
    let mut url = probed.final_url.clone();
    loop {
        let context = WorkerContext {
            client: client.clone(),
            url: url.clone(),
            validator: validator.clone(),
            total,
            writer: writer.clone(),
            shared: shared.clone(),
            limiter: limiter.clone(),
        };
        let error = run_workers(context, connections, &control, &listener, &prefix).await;
        shared.active.store(0, Ordering::Relaxed);
        match error {
            None => break,
            Some(error) if error.kind == ErrorKind::AuthExpired => {
                shared
                    .scheduler
                    .lock()
                    .unwrap_or_else(crate::recover_lock)
                    .requeue_active();
                listener(EngineEvent::Chunks(merge_chunks(
                    &prefix,
                    &shared.snapshot(),
                )));
                listener(EngineEvent::State(DownloadState::AwaitingUrl));
                match await_new_url(
                    &client,
                    &mut control,
                    Some(total),
                    probed.etag.as_deref(),
                    &listener,
                )
                .await
                {
                    Ok(Some(new_probe)) => {
                        url = new_probe.final_url;
                        validator = if_range_validator(
                            new_probe.etag.as_deref(),
                            new_probe.last_modified.as_deref(),
                        );
                    }
                    Ok(None) => break,
                    Err(error) => return Err(error),
                }
            }
            Some(error) => {
                // Persist the latest progress so a retry does not refetch finished bytes.
                shared
                    .scheduler
                    .lock()
                    .unwrap_or_else(crate::recover_lock)
                    .requeue_active();
                listener(EngineEvent::Chunks(merge_chunks(
                    &prefix,
                    &shared.snapshot(),
                )));
                return Err(error);
            }
        }
    }

    let stats = shared.stats();
    let done = shared
        .scheduler
        .lock()
        .unwrap_or_else(crate::recover_lock)
        .is_done();
    if done {
        writer.sync_async().await?;
        listener(EngineEvent::Progress {
            downloaded_bytes: total,
            active_connections: 0,
        });
        listener(EngineEvent::State(DownloadState::Completed));
        return Ok(DownloadOutcome {
            downloaded_bytes: total,
            state: DownloadState::Completed,
            resume: None,
            stats,
        });
    }

    shared
        .scheduler
        .lock()
        .unwrap_or_else(crate::recover_lock)
        .requeue_active();
    let chunks = merge_chunks(&prefix, &shared.snapshot());
    let downloaded: u64 = chunks.iter().map(|chunk| chunk.downloaded).sum();
    listener(EngineEvent::Progress {
        downloaded_bytes: downloaded,
        active_connections: 0,
    });
    if is_cancel(&control) {
        listener(EngineEvent::State(DownloadState::Cancelled));
        return Ok(DownloadOutcome {
            downloaded_bytes: downloaded,
            state: DownloadState::Cancelled,
            resume: None,
            stats,
        });
    }

    listener(EngineEvent::Chunks(chunks.clone()));
    listener(EngineEvent::State(DownloadState::Paused));
    Ok(DownloadOutcome {
        downloaded_bytes: downloaded,
        state: DownloadState::Paused,
        resume: Some(ResumeState {
            total_bytes: total,
            etag: probed.etag.clone(),
            last_modified: probed.last_modified.clone(),
            chunks,
        }),
        stats,
    })
}

/// Runs one generation of workers until they all stop; returns the first fatal error.
async fn run_workers(
    context: WorkerContext,
    connections: u16,
    control: &watch::Receiver<Option<DownloadControl>>,
    listener: &ProgressListener,
    prefix: &[Chunk],
) -> Option<EngineError> {
    let context = Arc::new(context);
    let shared = context.shared.clone();
    let mut workers = JoinSet::new();
    for index in 0..connections.max(1) {
        workers.spawn(worker(WorkerId(index), context.clone(), control.clone()));
    }

    let mut ticker = tokio::time::interval(PROGRESS_INTERVAL);
    let mut last_snapshot = Instant::now();
    let mut first_error: Option<EngineError> = None;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                listener(EngineEvent::Progress {
                    downloaded_bytes: shared.downloaded.load(Ordering::Relaxed),
                    active_connections: shared.active.load(Ordering::Relaxed),
                });
                if last_snapshot.elapsed() >= CHUNK_SNAPSHOT_INTERVAL {
                    // Take the snapshot first: the listener may persist it, and the
                    // scheduler lock must not be held while it does.
                    let snapshot = shared.snapshot();
                    listener(EngineEvent::Chunks(merge_chunks(prefix, &snapshot)));
                    last_snapshot = Instant::now();
                }
            }
            joined = workers.join_next() => {
                match joined {
                    None => break,
                    Some(Ok(Ok(()))) => {}
                    Some(Ok(Err(error))) => {
                        first_error.get_or_insert(error);
                        workers.abort_all();
                    }
                    Some(Err(join_error)) if join_error.is_cancelled() => {}
                    Some(Err(join_error)) => {
                        first_error.get_or_insert(EngineError::new(
                            ErrorKind::Network,
                            format!("worker failed: {join_error}"),
                        ));
                        workers.abort_all();
                    }
                }
            }
        }
    }
    first_error
}

fn prefix_chunks(state: &ResumeState) -> Vec<Chunk> {
    state
        .covered_ranges()
        .into_iter()
        .enumerate()
        .map(|(index, range)| Chunk {
            index: index as u32,
            start: range.start,
            end: range.end,
            downloaded: range.end - range.start,
        })
        .collect()
}

fn merge_chunks(prefix: &[Chunk], downloaded: &[Chunk]) -> Vec<Chunk> {
    let mut all = Vec::with_capacity(prefix.len() + downloaded.len());
    all.extend(prefix.iter().cloned());
    all.extend(downloaded.iter().cloned());
    all.sort_by_key(|chunk| chunk.start);
    for (index, chunk) in all.iter_mut().enumerate() {
        chunk.index = index as u32;
    }
    all
}
