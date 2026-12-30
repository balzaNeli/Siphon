//! Engine progress: telemetry right away, chunks and states written in order by a
//! separate task so SQLite never blocks the engine.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use siphon_core::engine::{EngineEvent, ProgressListener};
use siphon_core::state::DownloadState;
use siphon_core::types::{Chunk, DownloadId};
use siphon_store::db::StoreError;
use siphon_store::models::{ChunkRecord, ChunkStatus};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::util::{now_ms, report};
use super::QueueManager;

const PERSIST_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);

/// Progress the engine reports, written to the store off the engine's own task.
pub(super) enum Persist {
    Chunks(Vec<Chunk>),
    Size(u64),
    State(DownloadState),
}

impl QueueManager {
    pub(super) fn listener(
        self: &Arc<Self>,
        id: DownloadId,
        total: Option<u64>,
        persist: mpsc::UnboundedSender<Persist>,
    ) -> ProgressListener {
        let manager = Arc::clone(self);
        let total = Mutex::new(total);
        Arc::new(move |event| match event {
            EngineEvent::Progress {
                downloaded_bytes,
                active_connections,
            } => {
                let total = *total.lock().unwrap_or_else(siphon_core::recover_lock);
                manager
                    .aggregator
                    .lock()
                    .unwrap_or_else(siphon_core::recover_lock)
                    .update_progress(
                        id,
                        downloaded_bytes,
                        total,
                        active_connections,
                        Instant::now(),
                    )
            }
            EngineEvent::Uploaded { uploaded_bytes } => manager
                .aggregator
                .lock()
                .unwrap_or_else(siphon_core::recover_lock)
                .update_upload(id, uploaded_bytes, Instant::now()),
            EngineEvent::Metadata {
                total_bytes: Some(bytes),
            } => {
                // Estimates only grow (a media capture learns its second stream later).
                let mut known = total.lock().unwrap_or_else(siphon_core::recover_lock);
                if known.is_none_or(|current| bytes > current) {
                    *known = Some(bytes);
                    let _ = persist.send(Persist::Size(bytes));
                }
            }
            EngineEvent::Metadata { total_bytes: None } => {}
            EngineEvent::Chunks(chunks) => {
                let _ = persist.send(Persist::Chunks(chunks));
            }
            EngineEvent::State(
                state @ (DownloadState::Downloading
                | DownloadState::AwaitingUrl
                | DownloadState::Retrying),
            ) => {
                manager.emit_state(id, state, None);
                let _ = persist.send(Persist::State(state));
            }
            // Paused, completed and cancelled are recorded from the outcome, after
            // verification and cleanup; errors arrive through the outcome as well.
            EngineEvent::State(_) | EngineEvent::Error(_) => {}
        })
    }

    pub(super) fn spawn_persister(
        self: &Arc<Self>,
        id: DownloadId,
    ) -> (mpsc::UnboundedSender<Persist>, JoinHandle<()>) {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let manager = Arc::clone(self);
        let task = tokio::spawn(async move {
            while let Some(item) = rx.recv().await {
                manager.persist(id, item);
            }
        });
        (tx, task)
    }

    pub(super) fn persist(&self, id: DownloadId, item: Persist) {
        let result = match item {
            Persist::Chunks(chunks) => {
                let downloaded: u64 = chunks.iter().map(|chunk| chunk.downloaded).sum();
                self.db
                    .replace_chunks(id, &chunk_records(&chunks))
                    .and_then(|()| self.db.update_download_progress(id, downloaded, now_ms()))
            }
            Persist::Size(bytes) => self.db.update_download_size(id, Some(bytes)),
            Persist::State(state) => {
                self.db
                    .transition_download_state(id, state, None)
                    .and_then(|_| match state {
                        DownloadState::Downloading => self.db.mark_started(id),
                        _ => Ok(()),
                    })
            }
        };
        match result {
            // The record was removed while running; nothing left to update.
            Err(StoreError::NotFound) => {}
            Err(StoreError::Sqlite(_)) if self.is_removed(id) => {}
            Err(error) => report("saving progress", error),
            Ok(()) => {}
        }
    }
}

pub(super) async fn flush(persister: JoinHandle<()>) {
    if tokio::time::timeout(PERSIST_FLUSH_TIMEOUT, persister)
        .await
        .is_err()
    {
        report("saving progress", "timed out waiting for pending writes");
    }
}

pub(super) fn chunk_records(chunks: &[Chunk]) -> Vec<ChunkRecord> {
    chunks
        .iter()
        .map(|chunk| ChunkRecord {
            index: chunk.index,
            start: chunk.start,
            end: chunk.end,
            downloaded: chunk.downloaded,
            status: if chunk.downloaded >= chunk.end.saturating_sub(chunk.start) {
                ChunkStatus::Done
            } else if chunk.downloaded > 0 {
                ChunkStatus::Active
            } else {
                ChunkStatus::Pending
            },
        })
        .collect()
}
