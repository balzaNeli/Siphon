use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use reqwest::header::{IF_RANGE, RANGE};
use tokio::sync::{watch, Notify};
use tokio::task::JoinSet;
use url::Url;

use crate::chunk::{plan_initial, ChunkRange};
use crate::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities,
    EngineEvent, ProgressListener,
};
use crate::http::probe::{probe, total_from_content_range};
use crate::limiter::SpeedLimiter;
use crate::retry::{classify_status, Backoff, EngineError, ErrorKind};
use crate::scheduler::{Assignment, ChunkScheduler, SchedulerAction, SchedulerConfig, WorkerId};
use crate::state::DownloadState;
use crate::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};
use crate::writer::FileWriter;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const CHUNK_SNAPSHOT_INTERVAL: Duration = Duration::from_secs(1);
const IDLE_RETRY: Duration = Duration::from_millis(100);
const MAX_RETRIES: u32 = 10;
const BACKOFF_BASE: Duration = Duration::from_millis(500);
const BACKOFF_CAP: Duration = Duration::from_secs(60);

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
            min_chunk: 1024 * 1024,
            limiter: Arc::new(SpeedLimiter::new(None)),
        }
    }

    pub fn with_config(connections: u16, min_chunk: u64) -> Self {
        Self {
            client: reqwest::Client::new(),
            connections,
            min_chunk,
            limiter: Arc::new(SpeedLimiter::new(None)),
        }
    }

    pub fn with_limiter(mut self, limiter: Arc<SpeedLimiter>) -> Self {
        self.limiter = limiter;
        self
    }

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

        let (control, control_rx) = watch::channel(None::<DownloadControl>);
        let client = self.client.clone();
        let multi = probed.supports_ranges && probed.total_bytes.is_some() && self.connections > 1;
        let settings = EngineSettings {
            connections: self.connections.max(1),
            min_chunk: self.min_chunk,
        };
        let limiter = self.limiter.clone();
        let join = tokio::spawn(async move {
            if multi {
                run_multi(
                    client, task, listener, control_rx, probed, settings, limiter,
                )
                .await
            } else {
                run_single_stream(client, task, listener, control_rx, probed, limiter).await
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

async fn validate_resume(
    client: &reqwest::Client,
    probed: &Probe,
    resume: &ResumeState,
) -> Result<(), EngineError> {
    if !probed.supports_ranges {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "server no longer supports range requests",
        ));
    }
    let start: u64 = resume.chunks.iter().map(|chunk| chunk.downloaded).sum();
    if start >= resume.total_bytes {
        return Ok(());
    }
    if let Some(total) = probed.total_bytes {
        if total != resume.total_bytes {
            return Err(EngineError::new(
                ErrorKind::ResourceChanged,
                "resource size changed",
            ));
        }
    }

    let mut request = client
        .get(probed.final_url.clone())
        .header(RANGE, format!("bytes={start}-"));
    if let Some(validator) = resume.etag.clone().or_else(|| resume.last_modified.clone()) {
        request = request.header(IF_RANGE, validator);
    }
    let response = request.send().await.map_err(network_error)?;
    match response.status() {
        reqwest::StatusCode::PARTIAL_CONTENT => {
            if let Some(total) = total_from_content_range(&response) {
                if total != resume.total_bytes {
                    return Err(EngineError::new(
                        ErrorKind::ResourceChanged,
                        "resource size changed",
                    ));
                }
            }
            Ok(())
        }
        reqwest::StatusCode::OK => Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "resource changed since the download was paused",
        )),
        status => Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("resume validation failed with HTTP {status}"),
        )),
    }
}

async fn run_single_stream(
    client: reqwest::Client,
    task: DownloadTask,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
    probed: Probe,
    limiter: Arc<SpeedLimiter>,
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

    let writer = if resume.is_some() {
        FileWriter::resume(&path, total)?
    } else {
        FileWriter::create(&path, total)?
    };
    listener(EngineEvent::State(DownloadState::Downloading));

    let mut downloaded = start_offset;
    let mut retries = 0u32;
    let mut backoff = Backoff::new(BACKOFF_BASE, BACKOFF_CAP);
    let mut current_url = probed.final_url.clone();

    'request: loop {
        let mut request = client.get(current_url.clone());
        if downloaded > 0 {
            request = request.header(RANGE, format!("bytes={downloaded}-"));
            if let Some(validator) = probed.etag.clone().or_else(|| probed.last_modified.clone()) {
                request = request.header(IF_RANGE, validator);
            }
        }
        let mut response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                if error.is_timeout() || error.is_connect() || error.is_request() {
                    retry(&mut retries, &mut backoff).await?;
                    continue 'request;
                }
                return Err(network_error(error));
            }
        };

        let status = response.status();
        if matches!(status.as_u16(), 401 | 403 | 410) {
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
                Some(url) => {
                    current_url = url;
                    continue 'request;
                }
                None => {
                    return Ok(stop_single(
                        downloaded, total, &probed, retries, &control, &listener,
                    ));
                }
            }
        }
        if !status.is_success() {
            return Err(EngineError::new(
                classify_status(status.as_u16()),
                format!("download failed with HTTP {status}"),
            ));
        }
        if downloaded > 0 && status == reqwest::StatusCode::OK {
            return Err(EngineError::new(
                ErrorKind::ResourceChanged,
                "server ignored range on resume",
            ));
        }

        let mut last_emit = Instant::now();
        loop {
            tokio::select! {
                changed = control.changed() => {
                    if changed.is_ok() {
                        let action = control.borrow_and_update().clone();
                        if matches!(action, Some(DownloadControl::Pause | DownloadControl::Cancel)) {
                            return Ok(stop_single(downloaded, total, &probed, retries, &control, &listener));
                        }
                    }
                }
                chunk = response.chunk() => {
                    match chunk {
                        Ok(Some(bytes)) => {
                            limiter.acquire(bytes.len() as u64).await;
                            writer.write_at(downloaded, &bytes)?;
                            downloaded += bytes.len() as u64;
                            if last_emit.elapsed() >= PROGRESS_INTERVAL {
                                listener(EngineEvent::Progress { downloaded_bytes: downloaded, active_connections: 1 });
                                last_emit = Instant::now();
                            }
                        }
                        Ok(None) => {
                            if total.is_some_and(|expected| downloaded < expected) {
                                retry(&mut retries, &mut backoff).await?;
                                continue 'request;
                            }
                            break 'request;
                        }
                        Err(_) => {
                            retry(&mut retries, &mut backoff).await?;
                            continue 'request;
                        }
                    }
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
    let cancelled = matches!(*control.borrow(), Some(DownloadControl::Cancel));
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
        let chunk = Chunk {
            index: 0,
            start: 0,
            end: downloaded,
            downloaded,
        };
        listener(EngineEvent::Chunks(vec![chunk.clone()]));
        Some(ResumeState {
            total_bytes: total.unwrap_or(downloaded),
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

async fn await_new_url(
    client: &reqwest::Client,
    control: &mut watch::Receiver<Option<DownloadControl>>,
    total: Option<u64>,
    expected_etag: Option<&str>,
    listener: &ProgressListener,
) -> Result<Option<Url>, EngineError> {
    loop {
        if control.changed().await.is_err() {
            return Ok(None);
        }
        let action = control.borrow_and_update().clone();
        match action {
            Some(DownloadControl::UpdateUrl(url)) => {
                let probed = probe(client, &url).await?;
                if let Some(total) = total {
                    if probed.total_bytes != Some(total) {
                        return Err(EngineError::new(
                            ErrorKind::ResourceChanged,
                            "resource size changed",
                        ));
                    }
                }
                if !validators_compatible(expected_etag, probed.etag.as_deref()) {
                    return Err(EngineError::new(
                        ErrorKind::ResourceChanged,
                        "resource changed at the new url",
                    ));
                }
                listener(EngineEvent::State(DownloadState::Downloading));
                return Ok(Some(url));
            }
            Some(DownloadControl::Pause | DownloadControl::Cancel) => return Ok(None),
            _ => {}
        }
    }
}

fn validators_compatible(old: Option<&str>, new: Option<&str>) -> bool {
    match (old, new) {
        (Some(old), Some(new)) => old == new,
        _ => true,
    }
}

struct MultiShared {
    scheduler: Mutex<ChunkScheduler>,
    notify: Notify,
    downloaded: AtomicU64,
    active: AtomicU16,
    steals: AtomicU32,
    retries: AtomicU32,
}

struct WorkerContext {
    client: reqwest::Client,
    url: Url,
    writer: Arc<FileWriter>,
    shared: Arc<MultiShared>,
    limiter: Arc<SpeedLimiter>,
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
    limiter: Arc<SpeedLimiter>,
) -> Result<DownloadOutcome, EngineError> {
    let total = probed
        .total_bytes
        .expect("multi-connection requires a known size");
    let path = task.spec.destination_dir.join(&task.spec.filename);
    let resume = task.resume;

    let prefix = resume
        .as_ref()
        .map(|state| prefix_chunks(&state.chunks))
        .unwrap_or_default();
    let baseline: u64 = prefix.iter().map(|chunk| chunk.downloaded).sum();
    let ranges = match &resume {
        Some(state) => remaining_ranges(state),
        None => plan_initial(total, settings.connections, settings.min_chunk),
    };

    let writer = Arc::new(if resume.is_some() {
        FileWriter::resume(&path, Some(total))?
    } else {
        FileWriter::create(&path, Some(total))?
    });

    listener(EngineEvent::State(DownloadState::Downloading));

    if ranges.is_empty() {
        let writer = Arc::try_unwrap(writer).map_err(|_| {
            EngineError::new(
                ErrorKind::Network,
                "file writers still in use after workers ended",
            )
        })?;
        writer.finish()?;
        listener(EngineEvent::State(DownloadState::Completed));
        return Ok(DownloadOutcome {
            downloaded_bytes: total,
            state: DownloadState::Completed,
            resume: None,
            stats: EngineStats::default(),
        });
    }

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
        downloaded: AtomicU64::new(baseline),
        active: AtomicU16::new(0),
        steals: AtomicU32::new(0),
        retries: AtomicU32::new(0),
    });

    let mut workers = JoinSet::new();
    for index in 0..settings.connections {
        workers.spawn(worker(
            WorkerId(index),
            WorkerContext {
                client: client.clone(),
                url: probed.final_url.clone(),
                writer: writer.clone(),
                shared: shared.clone(),
                limiter: limiter.clone(),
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

    let snapshot = shared.scheduler.lock().expect("scheduler").snapshot();
    let stats = EngineStats {
        steals: shared.steals.load(Ordering::SeqCst),
        retries: shared.retries.load(Ordering::SeqCst),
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

    let chunks = merge_chunks(&prefix, &snapshot);
    let downloaded: u64 = chunks.iter().map(|chunk| chunk.downloaded).sum();
    let action = control.borrow().clone();
    if matches!(action, Some(DownloadControl::Cancel)) {
        listener(EngineEvent::Progress {
            downloaded_bytes: downloaded,
            active_connections: 0,
        });
        listener(EngineEvent::State(DownloadState::Cancelled));
        return Ok(DownloadOutcome {
            downloaded_bytes: downloaded,
            state: DownloadState::Cancelled,
            resume: None,
            stats,
        });
    }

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
    let mut retries = 0u32;
    let mut backoff = Backoff::new(BACKOFF_BASE, BACKOFF_CAP);
    loop {
        let end = assignment.end.load(Ordering::SeqCst);
        let pos = assignment.position.load(Ordering::SeqCst);
        if pos >= end {
            return Ok(true);
        }

        context.shared.active.fetch_add(1, Ordering::SeqCst);
        let request = context
            .client
            .get(context.url.clone())
            .header(RANGE, format!("bytes={pos}-{}", end - 1));
        let result = stream_range(request, context, assignment, control, worker).await;
        context.shared.active.fetch_sub(1, Ordering::SeqCst);

        match result {
            Ok(RangeEnd::Complete) => return Ok(true),
            Ok(RangeEnd::Interrupted) => return Ok(false),
            Ok(RangeEnd::Closed) => {
                retry_shared(&context.shared, &mut retries, &mut backoff).await?
            }
            Err(error) if error.is_retryable() => {
                retry_shared(&context.shared, &mut retries, &mut backoff).await?
            }
            Err(error) => return Err(error),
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
                        context.limiter.acquire(allowed as u64).await;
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

async fn retry(retries: &mut u32, backoff: &mut Backoff) -> Result<(), EngineError> {
    if *retries >= MAX_RETRIES {
        return Err(EngineError::new(ErrorKind::Network, "retry limit reached"));
    }
    *retries += 1;
    tokio::time::sleep(backoff.next_delay(fastrand::f64())).await;
    Ok(())
}

async fn retry_shared(
    shared: &MultiShared,
    retries: &mut u32,
    backoff: &mut Backoff,
) -> Result<(), EngineError> {
    if *retries >= MAX_RETRIES {
        return Err(EngineError::new(ErrorKind::Network, "retry limit reached"));
    }
    *retries += 1;
    shared.retries.fetch_add(1, Ordering::SeqCst);
    tokio::time::sleep(backoff.next_delay(fastrand::f64())).await;
    Ok(())
}

fn prefix_chunks(chunks: &[Chunk]) -> Vec<Chunk> {
    chunks
        .iter()
        .filter(|chunk| chunk.downloaded > 0)
        .map(|chunk| Chunk {
            index: chunk.index,
            start: chunk.start,
            end: chunk.start + chunk.downloaded,
            downloaded: chunk.downloaded,
        })
        .collect()
}

fn remaining_ranges(state: &ResumeState) -> Vec<ChunkRange> {
    state
        .chunks
        .iter()
        .filter_map(|chunk| {
            let start = chunk.start + chunk.downloaded;
            (start < chunk.end).then_some(ChunkRange {
                start,
                end: chunk.end,
            })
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

fn network_error(error: reqwest::Error) -> EngineError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    EngineError::new(kind, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::validators_compatible;

    #[test]
    fn validators_must_match_when_both_exist() {
        assert!(validators_compatible(Some("\"v1\""), Some("\"v1\"")));
        assert!(!validators_compatible(Some("\"v1\""), Some("\"v2\"")));
        assert!(validators_compatible(None, Some("\"v2\"")));
        assert!(validators_compatible(Some("\"v1\""), None));
    }
}
