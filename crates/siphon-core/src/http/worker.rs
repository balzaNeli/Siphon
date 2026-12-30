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
    check_partial, flush_buffer, is_auth_status, is_stop, network_error, BACKOFF_BASE, BACKOFF_CAP,
    IDLE_RETRY, IO_BUFFER_SIZE, MAX_RETRIES, SPEED_REPORT_INTERVAL,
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
        self.scheduler
            .lock()
            .unwrap_or_else(crate::recover_lock)
            .snapshot()
    }

    pub(super) fn stats(&self) -> EngineStats {
        EngineStats {
            steals: self.steals.load(Ordering::Relaxed),
            retries: self.retries.load(Ordering::Relaxed),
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
            .unwrap_or_else(crate::recover_lock)
            .next(id, Instant::now());

        let assignment = match action {
            SchedulerAction::Assign(assignment) => assignment,
            SchedulerAction::Steal(assignment) => {
                context.shared.steals.fetch_add(1, Ordering::Relaxed);
                assignment
            }
            SchedulerAction::Idle => {
                if context
                    .shared
                    .scheduler
                    .lock()
                    .unwrap_or_else(crate::recover_lock)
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
            .unwrap_or_else(crate::recover_lock)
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

        struct ActiveGuard<'a>(&'a AtomicU16);
        impl Drop for ActiveGuard<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        context.shared.active.fetch_add(1, Ordering::Relaxed);
        let _active_guard = ActiveGuard(&context.shared.active);
        let result = stream_range(context, assignment, control, worker, pos, end).await;
        drop(_active_guard);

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

    let mut pos = pos;
    // One allocation per worker, reused for every read: 128 KiB positional writes
    // instead of one `pwrite` per socket chunk.
    let mut buffer: Vec<u8> = Vec::with_capacity(IO_BUFFER_SIZE);
    let mut last_report: Option<Instant> = None;

    loop {
        tokio::select! {
            changed = control.changed() => {
                if changed.is_err() || is_stop(&control.borrow_and_update().clone()) {
                    flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                    return Ok(RangeEnd::Interrupted);
                }
            }
            chunk = response.chunk() => {
                match chunk {
                    Ok(Some(bytes)) => {
                        let mut data: &[u8] = &bytes;
                        while !data.is_empty() {
                            let end = assignment.end.load(Ordering::SeqCst);
                            let buffer_room = IO_BUFFER_SIZE - buffer.len();
                            let range_room = end.saturating_sub(pos + buffer.len() as u64);
                            let take = (range_room.min(buffer_room as u64) as usize).min(data.len());
                            if take == 0 {
                                flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                                return Ok(RangeEnd::Complete);
                            }
                            context.limiter.acquire(take as u64).await;
                            // A steal may have shrunk the range while we waited for bandwidth.
                            let end = assignment.end.load(Ordering::SeqCst);
                            let room = end
                                .saturating_sub(pos + buffer.len() as u64)
                                .min((IO_BUFFER_SIZE - buffer.len()) as u64)
                                as usize;
                            let take = take.min(room);
                            if take == 0 {
                                flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                                return Ok(RangeEnd::Complete);
                            }
                            buffer.extend_from_slice(&data[..take]);
                            data = &data[take..];
                            if buffer.len() == IO_BUFFER_SIZE {
                                flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                            }
                            if pos + buffer.len() as u64 >= assignment.end.load(Ordering::SeqCst) {
                                flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                                return Ok(RangeEnd::Complete);
                            }
                        }
                    }
                    Ok(None) => {
                        flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                        return Ok(RangeEnd::Closed);
                    }
                    Err(error) => {
                        flush_progress(context, assignment, worker, &mut pos, &mut buffer, &mut last_report).await?;
                        return Err(network_error(error));
                    }
                }
            }
        }
    }
}

/// Flushes the coalesced buffer and publishes progress. The atomic position is the
/// only cross-worker state touched per write; the scheduler lock is taken at most
/// once per [`SPEED_REPORT_INTERVAL`] to refresh the EWMA used by work-stealing.
async fn flush_progress(
    context: &WorkerContext,
    assignment: &Assignment,
    worker: WorkerId,
    pos: &mut u64,
    buffer: &mut Vec<u8>,
    last_report: &mut Option<Instant>,
) -> Result<(), EngineError> {
    if buffer.is_empty() {
        return Ok(());
    }
    // A steal may have moved the end before this flush: never write past it.
    let end = assignment.end.load(Ordering::SeqCst);
    let allowed = buffer.len().min(end.saturating_sub(*pos) as usize);
    buffer.truncate(allowed);
    flush_buffer(&context.writer, pos, buffer).await?;
    assignment.position.store(*pos, Ordering::SeqCst);
    context
        .shared
        .downloaded
        .fetch_add(allowed as u64, Ordering::Relaxed);
    let now = Instant::now();
    if last_report.is_none_or(|last| now.duration_since(last) >= SPEED_REPORT_INTERVAL) {
        context
            .shared
            .scheduler
            .lock()
            .unwrap_or_else(crate::recover_lock)
            .report(worker, *pos, now);
        *last_report = Some(now);
    }
    Ok(())
}
