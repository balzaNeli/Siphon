use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use reqwest::header::RANGE;
use tokio::sync::{watch, Notify};
use tokio::task::JoinSet;
use url::Url;

use crate::chunk::plan_initial;
use crate::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities,
    EngineEvent, ProgressListener,
};
use crate::http::probe::probe;
use crate::retry::{classify_status, EngineError, ErrorKind};
use crate::scheduler::{Assignment, ChunkScheduler, SchedulerAction, SchedulerConfig, WorkerId};
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};
use crate::writer::FileWriter;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const CHUNK_SNAPSHOT_INTERVAL: Duration = Duration::from_secs(1);
const IDLE_RETRY: Duration = Duration::from_millis(100);
const MAX_REQUESTS_PER_RANGE: u32 = 10;

pub struct HttpDownloadEngine {
    client: reqwest::Client,
    connections: u16,
    min_chunk: u64,
}

impl HttpDownloadEngine {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            connections: 8,
            min_chunk: 1024 * 1024,
        }
    }

    pub fn with_config(connections: u16, min_chunk: u64) -> Self {
        Self {
            client: reqwest::Client::new(),
            connections,
            min_chunk,
        }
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
        let (control, control_rx) = watch::channel(None::<DownloadControl>);
        let client = self.client.clone();

        let multi = probed.supports_ranges
            && probed.total_bytes.is_some()
            && self.connections > 1
            && task.resume.is_none();

        let settings = EngineSettings {
            connections: self.connections.max(1),
            min_chunk: self.min_chunk,
        };
        let join = tokio::spawn(async move {
            if multi {
                run_multi(client, task, listener, control_rx, probed, settings).await
            } else {
                run_single_stream(client, task, listener, control_rx, probed).await
            }
        });
        Ok(DownloadHandle::new(control, join))
    }
}

#[derive(Clone, Copy)]
struct EngineSettings {
    connections: u16,
    min_chunk: u64,
}

async fn run_single_stream(
    client: reqwest::Client,
    task: DownloadTask,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
    probed: Probe,
) -> Result<DownloadOutcome, EngineError> {
    let DownloadTask { spec, resume } = task;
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
                    if matches!(action, Some(DownloadControl::Pause | DownloadControl::Cancel)) {
                        listener(EngineEvent::Progress { downloaded_bytes: downloaded, active_connections: 0 });
                        let state = if matches!(action, Some(DownloadControl::Pause)) { DownloadState::Paused } else { DownloadState::Cancelled };
                        let resume = if matches!(action, Some(DownloadControl::Pause)) {
                            let chunk = Chunk { index: 0, start: 0, end: downloaded, downloaded };
                            listener(EngineEvent::Chunks(vec![chunk.clone()]));
                            Some(ResumeState {
                                total_bytes: total.unwrap_or(downloaded),
                                etag: probed.etag.clone(),
                                last_modified: probed.last_modified.clone(),
                                chunks: vec![chunk],
                            })
                        } else {
                            None
                        };
                        listener(EngineEvent::State(state));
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

struct MultiShared {
    scheduler: Mutex<ChunkScheduler>,
    notify: Notify,
    downloaded: AtomicU64,
    active: AtomicU16,
    steals: AtomicU32,
}

struct WorkerContext {
    client: reqwest::Client,
    url: Url,
    writer: Arc<FileWriter>,
    shared: Arc<MultiShared>,
}

enum RangeEnd {
    Complete,
    Interrupted,
    Closed,
}

async fn run_multi(
    client: reqwest::Client,
    task: DownloadTask,
    listener: ProgressListener,
    control: watch::Receiver<Option<DownloadControl>>,
    probed: Probe,
    settings: EngineSettings,
) -> Result<DownloadOutcome, EngineError> {
    let total = probed
        .total_bytes
        .expect("multi-connection requires a known size");
    let path = task.spec.destination_dir.join(&task.spec.filename);
    let writer = Arc::new(FileWriter::create(&path, Some(total))?);
    let ranges = plan_initial(total, settings.connections, settings.min_chunk);
    let scheduler = ChunkScheduler::new(
        ranges,
        SchedulerConfig {
            min_chunk: settings.min_chunk,
            ..Default::default()
        },
    );
    let shared = Arc::new(MultiShared {
        scheduler: Mutex::new(scheduler),
        notify: Notify::new(),
        downloaded: AtomicU64::new(0),
        active: AtomicU16::new(0),
        steals: AtomicU32::new(0),
    });

    listener(EngineEvent::State(DownloadState::Downloading));

    let mut workers = JoinSet::new();
    for index in 0..settings.connections {
        workers.spawn(worker(
            WorkerId(index),
            WorkerContext {
                client: client.clone(),
                url: probed.final_url.clone(),
                writer: writer.clone(),
                shared: shared.clone(),
            },
            control.clone(),
        ));
    }

    let mut ticker = tokio::time::interval(PROGRESS_INTERVAL);
    let mut last_snapshot = Instant::now();
    let mut first_error: Option<EngineError> = None;

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                listener(EngineEvent::Progress {
                    downloaded_bytes: shared.downloaded.load(Ordering::SeqCst),
                    active_connections: shared.active.load(Ordering::SeqCst),
                });
                if last_snapshot.elapsed() >= CHUNK_SNAPSHOT_INTERVAL {
                    listener(EngineEvent::Chunks(shared.scheduler.lock().expect("scheduler").snapshot()));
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

    if let Some(error) = first_error {
        return Err(error);
    }

    let chunks = shared.scheduler.lock().expect("scheduler").snapshot();
    let downloaded = chunks.iter().map(|chunk| chunk.downloaded).sum::<u64>();
    let stats = EngineStats {
        steals: shared.steals.load(Ordering::SeqCst),
        retries: 0,
    };

    if shared.scheduler.lock().expect("scheduler").is_done() {
        let writer = Arc::try_unwrap(writer).map_err(|_| {
            EngineError::new(
                ErrorKind::Network,
                "file writers still in use after workers ended",
            )
        })?;
        writer.finish()?;
        listener(EngineEvent::Progress {
            downloaded_bytes: downloaded,
            active_connections: 0,
        });
        listener(EngineEvent::State(DownloadState::Completed));
        return Ok(DownloadOutcome {
            downloaded_bytes: downloaded,
            state: DownloadState::Completed,
            resume: None,
            stats,
        });
    }

    let action = control.borrow().clone();
    match action {
        Some(DownloadControl::Cancel) => {
            listener(EngineEvent::Progress {
                downloaded_bytes: downloaded,
                active_connections: 0,
            });
            listener(EngineEvent::State(DownloadState::Cancelled));
            Ok(DownloadOutcome {
                downloaded_bytes: downloaded,
                state: DownloadState::Cancelled,
                resume: None,
                stats,
            })
        }
        Some(DownloadControl::Pause | DownloadControl::UpdateUrl(_)) | None => {
            listener(EngineEvent::Progress {
                downloaded_bytes: downloaded,
                active_connections: 0,
            });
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
    }
}

async fn worker(
    id: WorkerId,
    context: WorkerContext,
    mut control: watch::Receiver<Option<DownloadControl>>,
) -> Result<(), EngineError> {
    loop {
        if matches!(
            *control.borrow(),
            Some(DownloadControl::Pause | DownloadControl::Cancel)
        ) {
            return Ok(());
        }

        let action = context
            .shared
            .scheduler
            .lock()
            .expect("scheduler")
            .next(id, Instant::now());

        match action {
            SchedulerAction::Assign(assignment) => {
                let completed =
                    download_assignment(&context, &assignment, &mut control, id).await?;
                if !completed {
                    return Ok(());
                }
                context
                    .shared
                    .scheduler
                    .lock()
                    .expect("scheduler")
                    .finish(id);
                context.shared.notify.notify_waiters();
            }
            SchedulerAction::Steal(assignment) => {
                context.shared.steals.fetch_add(1, Ordering::SeqCst);
                let completed =
                    download_assignment(&context, &assignment, &mut control, id).await?;
                if !completed {
                    return Ok(());
                }
                context
                    .shared
                    .scheduler
                    .lock()
                    .expect("scheduler")
                    .finish(id);
                context.shared.notify.notify_waiters();
            }
            SchedulerAction::Idle => {
                if context
                    .shared
                    .scheduler
                    .lock()
                    .expect("scheduler")
                    .is_done()
                {
                    return Ok(());
                }
                tokio::select! {
                    _ = context.shared.notify.notified() => {}
                    _ = tokio::time::sleep(IDLE_RETRY) => {}
                    changed = control.changed() => {
                        if changed.is_ok() {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
}

async fn download_assignment(
    context: &WorkerContext,
    assignment: &Assignment,
    control: &mut watch::Receiver<Option<DownloadControl>>,
    worker: WorkerId,
) -> Result<bool, EngineError> {
    let mut requests = 0u32;
    loop {
        let end = assignment.end.load(Ordering::SeqCst);
        let pos = assignment.position.load(Ordering::SeqCst);
        if pos >= end {
            return Ok(true);
        }
        requests += 1;
        if requests > MAX_REQUESTS_PER_RANGE {
            return Err(EngineError::new(
                ErrorKind::Network,
                format!(
                    "range {}-{end} kept closing before completion",
                    assignment.start
                ),
            ));
        }

        context.shared.active.fetch_add(1, Ordering::SeqCst);
        let request = context
            .client
            .get(context.url.clone())
            .header(RANGE, format!("bytes={pos}-{}", end - 1));
        let result = stream_range(request, context, assignment, control, worker).await;
        context.shared.active.fetch_sub(1, Ordering::SeqCst);

        match result? {
            RangeEnd::Complete => return Ok(true),
            RangeEnd::Interrupted => return Ok(false),
            RangeEnd::Closed => continue,
        }
    }
}

async fn stream_range(
    request: reqwest::RequestBuilder,
    context: &WorkerContext,
    assignment: &Assignment,
    control: &mut watch::Receiver<Option<DownloadControl>>,
    worker: WorkerId,
) -> Result<RangeEnd, EngineError> {
    let mut response = request.send().await.map_err(network_error)?;
    let status = response.status();
    if status == reqwest::StatusCode::OK {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "server ignored range request",
        ));
    }
    if !status.is_success() {
        return Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("range request failed with HTTP {status}"),
        ));
    }

    loop {
        let end = assignment.end.load(Ordering::SeqCst);
        let pos = assignment.position.load(Ordering::SeqCst);
        if pos >= end {
            return Ok(RangeEnd::Complete);
        }
        tokio::select! {
            changed = control.changed() => {
                if changed.is_ok() {
                    match control.borrow_and_update().clone() {
                        Some(DownloadControl::Pause | DownloadControl::Cancel) => return Ok(RangeEnd::Interrupted),
                        Some(DownloadControl::UpdateUrl(_)) | None => {}
                    }
                } else {
                    return Ok(RangeEnd::Interrupted);
                }
            }
            chunk = response.chunk() => {
                match chunk {
                    Ok(Some(bytes)) => {
                        let end = assignment.end.load(Ordering::SeqCst);
                        let pos = assignment.position.load(Ordering::SeqCst);
                        if pos >= end {
                            return Ok(RangeEnd::Complete);
                        }
                        let allowed = ((end - pos).min(bytes.len() as u64)) as usize;
                        context.writer.write_at(pos, &bytes[..allowed])?;
                        let new_pos = pos + allowed as u64;
                        assignment.position.store(new_pos, Ordering::SeqCst);
                        context.shared.downloaded.fetch_add(allowed as u64, Ordering::SeqCst);
                        context.shared.scheduler.lock().expect("scheduler").report(worker, new_pos, Instant::now());
                    }
                    Ok(None) => return Ok(RangeEnd::Closed),
                    Err(error) => return Err(network_error(error)),
                }
            }
        }
    }
}

fn network_error(error: reqwest::Error) -> EngineError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    EngineError::new(kind, error.to_string())
}
