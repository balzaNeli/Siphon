#![allow(dead_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use siphon_core::engine::{
    DownloadControl, DownloadEngine, DownloadHandle, DownloadOutcome, EngineCapabilities,
    EngineEvent, ProgressListener,
};
use siphon_core::protocol::MediaFormat;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::{Chunk, DownloadTask, EngineStats, Probe, ResumeState};
use tokio::sync::watch;
use url::Url;

pub struct FakeEngine {
    pub active: Arc<AtomicUsize>,
    pub max_active: Arc<AtomicUsize>,
    pub content: Vec<u8>,
    pub fail_with: Option<EngineError>,
    /// Fails this many starts with a transient network error before working.
    pub transient_failures: Arc<AtomicUsize>,
    pub start_delay: Duration,
    pub starts: Arc<AtomicUsize>,
}

impl FakeEngine {
    pub fn new(content: Vec<u8>) -> Self {
        Self {
            active: Arc::new(AtomicUsize::new(0)),
            max_active: Arc::new(AtomicUsize::new(0)),
            content,
            fail_with: None,
            transient_failures: Arc::new(AtomicUsize::new(0)),
            start_delay: Duration::ZERO,
            starts: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn with_start_delay(mut self, delay: Duration) -> Self {
        self.start_delay = delay;
        self
    }

    pub fn with_transient_failures(self, count: usize) -> Self {
        self.transient_failures.store(count, Ordering::SeqCst);
        self
    }

    pub fn failing(error: EngineError) -> Self {
        Self {
            active: Arc::new(AtomicUsize::new(0)),
            max_active: Arc::new(AtomicUsize::new(0)),
            content: Vec::new(),
            fail_with: Some(error),
            transient_failures: Arc::new(AtomicUsize::new(0)),
            start_delay: Duration::ZERO,
            starts: Arc::new(AtomicUsize::new(0)),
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
            content_type: Some("application/zip".into()),
            protocol: siphon_core::protocol::Protocol::Http,
        })
    }

    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        if !self.start_delay.is_zero() {
            tokio::time::sleep(self.start_delay).await;
        }
        if let Some(error) = &self.fail_with {
            return Err(error.clone());
        }
        if self
            .transient_failures
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok()
        {
            return Err(EngineError::new(ErrorKind::Network, "connection refused"));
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

/// Fakes the torrent and media engines: writes one or more files into the working
/// folder named by the task, reporting the size only once started.
pub struct FolderEngine {
    pub name: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub starts: Arc<AtomicUsize>,
    /// The media format of every task started, in order.
    pub formats: Arc<Mutex<Vec<Option<MediaFormat>>>>,
}

impl FolderEngine {
    pub fn new(name: &str, files: &[(&str, &[u8])]) -> Self {
        Self {
            name: name.to_string(),
            files: files
                .iter()
                .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
                .collect(),
            starts: Arc::new(AtomicUsize::new(0)),
            formats: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

#[async_trait]
impl DownloadEngine for FolderEngine {
    fn capabilities(&self) -> EngineCapabilities {
        EngineCapabilities {
            ranges: false,
            resume: true,
            hash: false,
            p2p: true,
        }
    }

    async fn probe(&self, url: &Url) -> Result<Probe, EngineError> {
        Ok(Probe {
            final_url: url.clone(),
            filename: Some(self.name.clone()),
            total_bytes: None,
            supports_ranges: false,
            etag: None,
            last_modified: None,
            content_type: None,
            protocol: siphon_core::protocol::Protocol::Torrent,
        })
    }

    async fn start(
        &self,
        task: DownloadTask,
        listener: ProgressListener,
    ) -> Result<DownloadHandle, EngineError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        self.formats
            .lock()
            .expect("formats poisoned")
            .push(task.spec.media_format);
        let folder = task.spec.destination_dir.join(&task.spec.filename);
        let files = self.files.clone();
        let (control, mut receiver) = watch::channel(None);
        let join = tokio::spawn(async move {
            std::fs::create_dir_all(&folder).expect("working folder");
            let total: u64 = files.iter().map(|(_, bytes)| bytes.len() as u64).sum();
            listener(EngineEvent::Metadata {
                total_bytes: Some(total),
            });
            listener(EngineEvent::State(DownloadState::Downloading));
            let mut downloaded = 0u64;
            for (path, bytes) in &files {
                let target = folder.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).expect("file folder");
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(50)) => {}
                    changed = receiver.changed() => {
                        if changed.is_ok() {
                            let state = match *receiver.borrow_and_update() {
                                Some(DownloadControl::Cancel) => DownloadState::Cancelled,
                                _ => DownloadState::Paused,
                            };
                            return Ok(DownloadOutcome { downloaded_bytes: downloaded, state, resume: None, stats: EngineStats::default() });
                        }
                    }
                }
                std::fs::write(&target, bytes).expect("fake file write");
                downloaded += bytes.len() as u64;
                listener(EngineEvent::Progress {
                    downloaded_bytes: downloaded,
                    active_connections: 2,
                });
                listener(EngineEvent::Uploaded {
                    uploaded_bytes: downloaded / 2,
                });
            }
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
