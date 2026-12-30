//! Runs queued downloads: dispatch, engine start with retries, progress persistence and
//! the final outcome (verification, rename, cleanup).

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use siphon_core::engine::{DownloadHandle, DownloadOutcome, ProgressListener};
use siphon_core::protocol::Protocol;
use siphon_core::retry::{Backoff, EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::{Chunk, DownloadId, DownloadSpec, DownloadTask, ResumeState};
use siphon_store::db::StoreError;
use siphon_store::models::DownloadRecord;
use tokio::sync::OwnedSemaphorePermit;
use url::Url;

use super::files;
use super::progress::chunk_records;
use super::progress::flush;
use super::slots::{ActiveSlot, Request};
use super::util::{now_ms, report};
use super::{remove_files, QueueError, QueueManager, TELEMETRY_TICK};

const START_BACKOFF_BASE: Duration = Duration::from_millis(500);
const START_BACKOFF_CAP: Duration = Duration::from_secs(30);

enum Started {
    Running(DownloadHandle),
    Interrupted(Request),
}

impl QueueManager {
    pub(super) async fn dispatch_loop(self: Arc<Self>) {
        self.dispatch.notify_one();
        loop {
            self.dispatch.notified().await;
            self.spawn_ready();
        }
    }

    pub(super) async fn telemetry_loop(self: Arc<Self>) {
        let mut ticker = tokio::time::interval(TELEMETRY_TICK);
        loop {
            ticker.tick().await;
            let batch = self
                .aggregator
                .lock()
                .unwrap_or_else(siphon_core::recover_lock)
                .snapshot(Instant::now());
            let _ = self.telemetry_tx.send(batch);
        }
    }

    fn spawn_ready(self: &Arc<Self>) {
        loop {
            let Ok(permit) = Arc::clone(&self.permits).try_acquire_owned() else {
                break;
            };
            let records = match self.db.list_downloads() {
                Ok(records) => records,
                Err(error) => {
                    report("listing queued downloads", error);
                    break;
                }
            };
            let running: HashSet<DownloadId> = self
                .active
                .lock()
                .unwrap_or_else(siphon_core::recover_lock)
                .keys()
                .copied()
                .collect();
            let Some(record) = records
                .into_iter()
                .filter(|record| {
                    record.state == DownloadState::Queued && !running.contains(&record.id)
                })
                .min_by_key(|record| record.created_at)
            else {
                break;
            };
            // The slot exists before the task does, so commands sent from now on are kept.
            {
                let mut active = self.active.lock().unwrap_or_else(siphon_core::recover_lock);
                // A permit may have been acquired just before shutdown closed dispatch.
                if self.permits.is_closed() {
                    break;
                }
                active.insert(record.id, ActiveSlot::default());
            }
            if let Err(error) = self.set_state(record.id, DownloadState::Probing, None) {
                report("starting download", error);
                self.active
                    .lock()
                    .unwrap_or_else(siphon_core::recover_lock)
                    .remove(&record.id);
                break;
            }
            let manager = Arc::clone(self);
            tokio::spawn(async move { manager.run_download(record.id, permit).await });
        }
    }

    async fn run_download(self: Arc<Self>, id: DownloadId, _permit: OwnedSemaphorePermit) {
        if let Err(error) = self.download_inner(id).await {
            let engine_error = match error {
                QueueError::Engine(engine_error) => engine_error,
                other => EngineError::new(ErrorKind::Storage, other.to_string()),
            };
            self.fail(id, &engine_error);
        }
        self.active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .remove(&id);
        self.dispatch.notify_one();
    }

    async fn download_inner(self: &Arc<Self>, id: DownloadId) -> Result<(), QueueError> {
        if let Some(request) = self.pending_request(id) {
            return self.apply_request(id, request);
        }
        let Some(record) = self.db.get_download(id)? else {
            return Ok(());
        };
        let url = Url::parse(&record.url)
            .map_err(|error| QueueError::InvalidUrl(format!("{}: {error}", record.url)))?;
        // Torrent and media engines resume from their own working folder.
        let resume = match record.protocol {
            Protocol::Http => self.resume_state(&record)?,
            Protocol::Torrent | Protocol::Media => None,
        };
        if let Some(state) = &resume {
            if state.covered_bytes() >= state.total_bytes {
                return self.finish_completed(id, state.total_bytes).await;
            }
        }

        let connections = self
            .db
            .get_settings()
            .map(|settings| settings.connections_per_download)
            .unwrap_or(self.config.connections_per_download);
        let task = DownloadTask {
            spec: DownloadSpec {
                id,
                url,
                destination_dir: record.dir.clone(),
                filename: files::part_name(&record.filename),
                connections,
                protocol: record.protocol,
                media_format: record.media_format,
            },
            resume,
        };

        let (persist_tx, persister) = self.spawn_persister(id);
        let listener = self.listener(id, record.size_bytes, persist_tx);
        let started = self.start_with_retries(id, task, listener.clone()).await;
        let handle = match started {
            Ok(Started::Running(handle)) => handle,
            Ok(Started::Interrupted(request)) => {
                drop(listener);
                flush(persister).await;
                return self.apply_request(id, request);
            }
            Err(error) => {
                drop(listener);
                flush(persister).await;
                return self.handle_engine_error(id, error);
            }
        };
        if let Some(slot) = self
            .active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .get_mut(&id)
        {
            slot.attach(handle.control());
        }

        let outcome = handle.wait().await;
        drop(listener);
        flush(persister).await;

        if let Some(request @ (Request::Remove(_) | Request::Restart)) = self.pending_request(id) {
            return self.apply_request(id, request);
        }
        match outcome {
            Ok(outcome) => self.handle_outcome(id, outcome).await,
            Err(error) => self.handle_engine_error(id, error),
        }
    }

    /// Starts the engine, retrying transient failures (network down, server errors) with
    /// backoff. A pause or cancel while starting or waiting interrupts it.
    async fn start_with_retries(
        self: &Arc<Self>,
        id: DownloadId,
        mut task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<Started, EngineError> {
        let wake = match self
            .active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .get(&id)
        {
            Some(slot) => slot.wake(),
            None => {
                return Err(EngineError::new(
                    ErrorKind::Cancelled,
                    "download not active",
                ))
            }
        };
        let mut backoff = Backoff::new(START_BACKOFF_BASE, START_BACKOFF_CAP);
        let mut attempt = 0u32;
        loop {
            let result = tokio::select! {
                result = self.engines.start(task.clone(), listener.clone()) => result,
                _ = wake.notified() => match self.pending_request(id) {
                    Some(request) => return Ok(Started::Interrupted(request)),
                    None => continue,
                },
            };
            match result {
                Ok(handle) => return Ok(Started::Running(handle)),
                Err(error) if error.is_retryable() && attempt < self.config.max_retries => {
                    attempt += 1;
                    if let Err(store_error) =
                        self.set_state(id, DownloadState::Retrying, Some(&error))
                    {
                        report("marking download as retrying", store_error);
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(backoff.next_delay(fastrand::f64())) => {}
                        _ = wake.notified() => {}
                    }
                    if let Some(request) = self.pending_request(id) {
                        return Ok(Started::Interrupted(request));
                    }
                    // The user may have supplied a new url while we waited.
                    if let Ok(Some(record)) = self.db.get_download(id) {
                        if let Ok(url) = Url::parse(&record.url) {
                            task.spec.url = url;
                        }
                    }
                    if let Err(store_error) = self.set_state(id, DownloadState::Probing, None) {
                        report("marking download as probing", store_error);
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }

    async fn handle_outcome(
        self: &Arc<Self>,
        id: DownloadId,
        outcome: DownloadOutcome,
    ) -> Result<(), QueueError> {
        match outcome.state {
            DownloadState::Completed => self.finish_completed(id, outcome.downloaded_bytes).await,
            DownloadState::Paused => {
                if let Some(resume) = &outcome.resume {
                    self.db.replace_chunks(id, &chunk_records(&resume.chunks))?;
                }
                self.db
                    .update_download_progress(id, outcome.downloaded_bytes, now_ms())?;
                self.set_state(id, DownloadState::Paused, None)
            }
            DownloadState::Cancelled => match self.db.get_download(id)? {
                Some(record) => self.mark_cancelled(&record),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    fn handle_engine_error(&self, id: DownloadId, error: EngineError) -> Result<(), QueueError> {
        match self.pending_request(id) {
            Some(request) => self.apply_request(id, request),
            None if error.kind == ErrorKind::AuthExpired => {
                self.set_state(id, DownloadState::AwaitingUrl, Some(&error))
            }
            None => {
                self.fail(id, &error);
                Ok(())
            }
        }
    }

    /// Carries out a command for a download whose engine is not (or no longer) running.
    fn apply_request(&self, id: DownloadId, request: Request) -> Result<(), QueueError> {
        match request {
            Request::Remove(removed) => {
                remove_files(&removed)?;
                Ok(())
            }
            Request::Restart => match self.db.get_download(id)? {
                Some(record) => self.reset_and_requeue(&record),
                None => Ok(()),
            },
            Request::Cancel => match self.db.get_download(id)? {
                Some(record) => self.mark_cancelled(&record),
                None => Ok(()),
            },
            Request::Pause => self.set_state(id, DownloadState::Paused, None),
        }
    }

    fn fail(&self, id: DownloadId, error: &EngineError) {
        match self.set_state(id, DownloadState::Failed, Some(error)) {
            Ok(()) | Err(QueueError::Store(StoreError::NotFound)) => {}
            Err(store_error) => report("marking download as failed", store_error),
        }
    }

    pub(super) fn pending_request(&self, id: DownloadId) -> Option<Request> {
        self.active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .get(&id)
            .and_then(ActiveSlot::pending)
    }

    pub(super) fn is_removed(&self, id: DownloadId) -> bool {
        matches!(self.pending_request(id), Some(Request::Remove(_)))
    }

    /// Rebuilds what is already on disk. Downloads of unknown size cannot be resumed
    /// reliably and start over.
    fn resume_state(&self, record: &DownloadRecord) -> Result<Option<ResumeState>, QueueError> {
        let chunks = self.db.list_chunks(record.id)?;
        if chunks.is_empty() {
            return Ok(None);
        }
        files::adopt_legacy_partial(record)?;
        let part = files::part_path(&record.dir, &record.filename);
        let Some(total_bytes) = record.size_bytes.filter(|_| part.exists()) else {
            if !part.exists() && record.size_bytes.is_some() {
                eprintln!(
                    "siphon: partial file missing for {} ({}); restarting from 0",
                    record.filename, record.id
                );
            }
            self.db.replace_chunks(record.id, &[])?;
            self.db.update_download_progress(record.id, 0, now_ms())?;
            return Ok(None);
        };
        Ok(Some(ResumeState {
            total_bytes,
            etag: record.etag.clone(),
            last_modified: record.last_modified.clone(),
            chunks: chunks
                .iter()
                .map(|chunk| Chunk {
                    index: chunk.index,
                    start: chunk.start,
                    end: chunk.end,
                    downloaded: chunk.downloaded,
                })
                .collect(),
        }))
    }
}
