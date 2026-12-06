//! One connection of a multi-connection download: takes ranges from the scheduler
//! (or steals half of a slow neighbour's) and streams them into the file.

use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use reqwest::header::{IF_RANGE, RANGE};
use tokio::sync::{watch, Notify};
use url::Url;

use crate::engine::DownloadControl;
use crate::http::common::{
    check_partial, is_auth_status, is_stop, network_error, BACKOFF_BASE, BACKOFF_CAP, IDLE_RETRY,
    MAX_RETRIES,
};
use crate::limiter::SpeedLimiter;
use crate::retry::{classify_status, Backoff, EngineError, ErrorKind};
use crate::scheduler::{Assignment, ChunkScheduler, SchedulerAction, WorkerId};
use crate::types::{Chunk, EngineStats};
use crate::writer::FileWriter;

pub(super) struct MultiShared {
    pub(super) scheduler: Mutex<ChunkScheduler>,
    pub(super) notify: Notify,
    pub(super) downloaded: AtomicU64,
    pub(super) active: AtomicU16,
    pub(super) steals: AtomicU32,
    pub(super) retries: AtomicU32,
}

impl MultiShared {
    pub(super) fn snapshot(&self) -> Vec<Chunk> {
        self.scheduler.lock().expect("scheduler").snapshot()
    }

    pub(super) fn stats(&self) -> EngineStats {
        EngineStats {
            steals: self.steals.load(Ordering::SeqCst),
            retries: self.retries.load(Ordering::SeqCst),
        }
    }
}

pub(super) struct WorkerContext {
    pub(super) client: reqwest::Client,
    pub(super) url: Url,
    pub(super) validator: Option<String>,
    pub(super) total: u64,
    pub(super) writer: Arc<FileWriter>,
    pub(super) shared: Arc<MultiShared>,
    pub(super) limiter: Arc<SpeedLimiter>,
}

enum RangeEnd {
    Complete,
    Interrupted,
    Closed,
}

pub(super) async fn worker(
    id: WorkerId,
    context: Arc<WorkerContext>,
    mut control: watch::Receiver<Option<DownloadControl>>,
) -> Result<(), EngineError> {
    loop {
        if is_stop(&control.borrow().clone()) {
            return Ok(());
        }

        let action = context
            .shared
            .scheduler
            .lock()
            .expect("scheduler")
            .next(id, Instant::now());

        let assignment = match action {
            SchedulerAction::Assign(assignment) => assignment,
            SchedulerAction::Steal(assignment) => {
                context.shared.steals.fetch_add(1, Ordering::SeqCst);
                assignment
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
                        if changed.is_err() || is_stop(&control.borrow_and_update().clone()) {
                            return Ok(());
                        }
                    }
                }
                continue;
            }
        };

        if !download_assignment(&context, &assignment, &mut control, id).await? {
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
}

/// Returns `Ok(false)` when interrupted by pause or cancel.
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
        let result = stream_range(context, assignment, control, worker, pos, end).await;
        context.shared.active.fetch_sub(1, Ordering::SeqCst);

        match result {
            Ok(RangeEnd::Complete) => return Ok(true),
            Ok(RangeEnd::Interrupted) => return Ok(false),
            Ok(RangeEnd::Closed) => {}
            Err(error) if error.is_retryable() => {}
            Err(error) => return Err(error),
        }
        if retries >= MAX_RETRIES {
            return Err(EngineError::new(ErrorKind::Network, "retry limit reached"));
        }
        retries += 1;
        context.shared.retries.fetch_add(1, Ordering::SeqCst);
        tokio::select! {
            _ = tokio::time::sleep(backoff.next_delay(fastrand::f64())) => {}
            changed = control.changed() => {
                if changed.is_err() || is_stop(&control.borrow_and_update().clone()) {
                    return Ok(false);
                }
            }
        }
    }
}

async fn stream_range(
    context: &WorkerContext,
    assignment: &Assignment,
    control: &mut watch::Receiver<Option<DownloadControl>>,
    worker: WorkerId,
    pos: u64,
    end: u64,
) -> Result<RangeEnd, EngineError> {
    let mut request = context
        .client
        .get(context.url.clone())
        .header(RANGE, format!("bytes={pos}-{}", end - 1));
    if let Some(validator) = &context.validator {
        request = request.header(IF_RANGE, validator.clone());
    }
    let mut response = request.send().await.map_err(network_error)?;
    let status = response.status();
    if status == reqwest::StatusCode::OK {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "server ignored range request",
        ));
    }
    if is_auth_status(status.as_u16()) {
        return Err(EngineError::new(
            ErrorKind::AuthExpired,
            format!("range request failed with HTTP {status}"),
        ));
    }
    if !status.is_success() {
        return Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("range request failed with HTTP {status}"),
        ));
    }
    check_partial(&response, pos, Some(context.total))?;

    loop {
        tokio::select! {
            changed = control.changed() => {
                if changed.is_err() || is_stop(&control.borrow_and_update().clone()) {
                    return Ok(RangeEnd::Interrupted);
                }
            }
            chunk = response.chunk() => {
                match chunk {
                    Ok(Some(bytes)) => {
                        let pos = assignment.position.load(Ordering::SeqCst);
                        let end = assignment.end.load(Ordering::SeqCst);
                        if pos >= end {
                            return Ok(RangeEnd::Complete);
                        }
                        let allowed = (end - pos).min(bytes.len() as u64);
                        context.limiter.acquire(allowed).await;
                        // A steal may have shrunk the range while we waited for bandwidth.
                        let end = assignment.end.load(Ordering::SeqCst);
                        let allowed = allowed.min(end.saturating_sub(pos));
                        if allowed == 0 {
                            return Ok(RangeEnd::Complete);
                        }
                        context
                            .writer
                            .write_at_async(pos, bytes.slice(..allowed as usize))
                            .await?;
                        let new_pos = pos + allowed;
                        assignment.position.store(new_pos, Ordering::SeqCst);
                        context.shared.downloaded.fetch_add(allowed, Ordering::SeqCst);
                        context.shared.scheduler.lock().expect("scheduler").report(worker, new_pos, Instant::now());
                        if new_pos >= assignment.end.load(Ordering::SeqCst) {
                            return Ok(RangeEnd::Complete);
                        }
                    }
                    Ok(None) => return Ok(RangeEnd::Closed),
                    Err(error) => return Err(network_error(error)),
                }
            }
        }
    }
}
