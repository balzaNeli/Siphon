#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use siphon_core::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities,
    EngineEvent, ProgressListener,
};
use siphon_core::retry::EngineError;
use siphon_core::state::DownloadState;
use siphon_core::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};
use tokio::sync::watch;
use url::Url;

pub struct FakeEngine {
    pub active: Arc<AtomicUsize>,
    pub max_active: Arc<AtomicUsize>,
    pub content: Vec<u8>,
    pub fail_with: Option<EngineError>,
}

impl FakeEngine {
    pub fn new(content: Vec<u8>) -> Self {
        Self {
            active: Arc::new(AtomicUsize::new(0)),
            max_active: Arc::new(AtomicUsize::new(0)),
            content,
            fail_with: None,
        }
    }

    pub fn failing(error: EngineError) -> Self {
        Self {
            active: Arc::new(AtomicUsize::new(0)),
            max_active: Arc::new(AtomicUsize::new(0)),
            content: Vec::new(),
            fail_with: Some(error),
        }
    }

    pub fn max_concurrent(&self) -> usize {
        self.max_active.load(Ordering::SeqCst)
    }
}

struct ActiveGuard(Arc<AtomicUsize>);

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl DownloadEngine for FakeEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: true,
            resume: true,
            hash: true,
            p2p: false,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        Ok(Probe {
            final_url: url.clone(),
            filename: Some("file.zip".into()),
            total_bytes: Some(self.content.len() as u64),
            supports_ranges: true,
            etag: Some("\"v1\"".into()),
            last_modified: None,
        })
    }

    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        let active = self.active.clone();
        let current = active.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active.fetch_max(current, Ordering::SeqCst);
        let guard = ActiveGuard(active);
        let content = self.content.clone();
        let path = task.spec.destination_dir.join(&task.spec.filename);
        let (control, mut receiver) = watch::channel(None);

        let join = tokio::spawn(async move {
            let _guard = guard;
            let total = content.len() as u64;
            let mut downloaded = 0u64;
            listener(EngineEvent::State(DownloadState::Downloading));
            for piece in content.chunks(1024) {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(10)) => {}
                    changed = receiver.changed() => {
                        if changed.is_ok()
                            && matches!(*receiver.borrow_and_update(), Some(DownloadControl::Pause | DownloadControl::Cancel))
                        {
                            let cancelled = matches!(*receiver.borrow(), Some(DownloadControl::Cancel));
                            let state = if cancelled { DownloadState::Cancelled } else { DownloadState::Paused };
                            let chunk = Chunk { index: 0, start: 0, end: downloaded, downloaded };
                            let resume = if cancelled {
                                None
                            } else {
                                listener(EngineEvent::Chunks(vec![chunk.clone()]));
                                Some(ResumeState { total_bytes: total, etag: None, last_modified: None, chunks: vec![chunk] })
                            };
                            listener(EngineEvent::State(state));
                            return Ok(DownloadOutcome { downloaded_bytes: downloaded, state, resume, stats: EngineStats::default() });
                        }
                    }
                }
                downloaded += piece.len() as u64;
                listener(EngineEvent::Progress {
                    downloaded_bytes: downloaded,
                    active_connections: 1,
                });
            }
            std::fs::write(&path, &content).expect("fake download write");
            listener(EngineEvent::State(DownloadState::Completed));
            Ok(DownloadOutcome {
                downloaded_bytes: total,
                state: DownloadState::Completed,
                resume: None,
                stats: EngineStats::default(),
            })
        });

        Ok(DownloadHandle::new(control, join))
    }
}
