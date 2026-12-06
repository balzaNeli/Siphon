//! Queue orchestration: admission, the concurrency limit and each download's lifecycle.

mod commands;
mod completion;
mod files;
mod progress;
mod runner;
mod slots;
mod util;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use siphon_core::hash::HashAlgorithm;
use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::{is_supported_scheme, Protocol, SourceKind};
use siphon_core::retry::EngineError;
use siphon_core::router::EngineRouter;
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;
use siphon_store::db::{Database, StoreError};
use siphon_store::models::{ChunkRecord, DownloadRecord, Settings, SettingsPatch};
use tokio::sync::{broadcast, Notify, Semaphore};
use url::Url;
use uuid::Uuid;

use crate::telemetry::{TelemetryAggregator, TelemetryBatch};
use slots::{ActiveSlot, RemovedFiles, Request};
use util::{algo_str, normalize_expected_hash, now_ms};

const TELEMETRY_TICK: Duration = Duration::from_millis(200);
const SHUTDOWN_POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy)]
pub struct QueueConfig {
    pub max_active_downloads: u8,
    pub connections_per_download: u16,
    pub min_chunk_bytes: u64,
    /// Attempts to start a download (probe and resume check) before it fails.
    pub max_retries: u32,
    pub verify_hash_by_default: bool,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_active_downloads: 3,
            connections_per_download: 8,
            min_chunk_bytes: 1024 * 1024,
            max_retries: 10,
            verify_hash_by_default: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AddOptions {
    pub destination_dir: PathBuf,
    pub expected_hash: Option<String>,
    pub hash_algo: Option<HashAlgorithm>,
    pub kind: SourceKind,
}

impl AddOptions {
    pub fn new(destination_dir: PathBuf) -> Self {
        Self {
            destination_dir,
            expected_hash: None,
            hash_algo: None,
            kind: SourceKind::Auto,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error("store: {0}")]
    Store(#[from] StoreError),
    #[error("engine: {0}")]
    Engine(#[from] EngineError),
    #[error("invalid url: {0}")]
    InvalidUrl(String),
    #[error("invalid hash: {0}")]
    InvalidHash(String),
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
    #[error("{0}")]
    InvalidState(String),
    #[error("not found")]
    NotFound,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum QueueEvent {
    StateChanged {
        id: DownloadId,
        state: DownloadState,
        error: Option<String>,
    },
}

pub struct QueueManager {
    engines: EngineRouter,
    db: Arc<Database>,
    config: QueueConfig,
    limiter: Arc<SpeedLimiter>,
    permits: Arc<Semaphore>,
    max_active: AtomicUsize,
    active: Mutex<HashMap<DownloadId, ActiveSlot>>,
    /// Serializes name reservation so two concurrent adds never pick the same file.
    naming: Mutex<()>,
    dispatch: Notify,
    telemetry_tx: broadcast::Sender<TelemetryBatch>,
    events_tx: broadcast::Sender<QueueEvent>,
    aggregator: Mutex<TelemetryAggregator>,
}

impl QueueManager {
    pub fn new(
        engines: impl Into<EngineRouter>,
        db: Arc<Database>,
        config: QueueConfig,
        limiter: Arc<SpeedLimiter>,
    ) -> Self {
        let (telemetry_tx, _) = broadcast::channel(64);
        let (events_tx, _) = broadcast::channel(256);
        let max_active = usize::from(config.max_active_downloads.max(1));
        Self {
            engines: engines.into(),
            db,
            config,
            limiter,
            permits: Arc::new(Semaphore::new(max_active)),
            max_active: AtomicUsize::new(max_active),
            active: Mutex::new(HashMap::new()),
            naming: Mutex::new(()),
            dispatch: Notify::new(),
            telemetry_tx,
            events_tx,
            aggregator: Mutex::new(TelemetryAggregator::new()),
        }
    }

    pub fn limiter(&self) -> Arc<SpeedLimiter> {
        Arc::clone(&self.limiter)
    }

    pub fn start(self: &Arc<Self>) {
        let manager = Arc::clone(self);
        tokio::spawn(async move { manager.dispatch_loop().await });
        let manager = Arc::clone(self);
        tokio::spawn(async move { manager.telemetry_loop().await });
    }

    /// Requeues downloads interrupted by a crash or exit so they continue from their chunks.
    pub fn recover(&self) -> Result<(), QueueError> {
        for record in self.db.list_downloads()? {
            if matches!(
                record.state,
                DownloadState::Probing
                    | DownloadState::Downloading
                    | DownloadState::Retrying
                    | DownloadState::Verifying
            ) {
                self.db
                    .update_download_state(record.id, DownloadState::Queued, None)?;
            }
        }
        self.dispatch.notify_one();
        Ok(())
    }

    pub async fn add(&self, url: Url, options: AddOptions) -> Result<DownloadId, QueueError> {
        if !is_supported_scheme(&url) {
            return Err(QueueError::InvalidUrl(url.to_string()));
        }
        let (expected_hash, hash_algo) =
            normalize_expected_hash(options.expected_hash, options.hash_algo)?;
        let probed = self.engines.probe(&url, options.kind).await?;
        if probed.protocol != Protocol::Http && expected_hash.is_some() {
            return Err(QueueError::InvalidHash(
                "o checksum só pode ser conferido em downloads HTTP".into(),
            ));
        }
        std::fs::create_dir_all(&options.destination_dir)?;
        let raw_name = probed
            .filename
            .clone()
            .unwrap_or_else(|| "download".to_string());
        let connections = self
            .db
            .get_settings()
            .map(|settings| settings.connections_per_download)
            .unwrap_or(self.config.connections_per_download);

        let id = Uuid::new_v4();
        let now = now_ms();
        let _naming = self.naming.lock().expect("naming poisoned");
        let filename = files::reserve_name(&self.db, &options.destination_dir, &raw_name)?;
        let record = DownloadRecord {
            id,
            url: url.to_string(),
            final_url: Some(probed.final_url.to_string()),
            dir: options.destination_dir,
            category: files::categorize(probed.protocol, &filename).to_string(),
            filename,
            size_bytes: probed.total_bytes,
            downloaded_bytes: 0,
            etag: probed.etag.clone(),
            last_modified: probed.last_modified.clone(),
            supports_ranges: probed.supports_ranges,
            connections,
            state: DownloadState::Queued,
            error_kind: None,
            error_message: None,
            expected_hash,
            hash_algo: hash_algo.map(algo_str).map(str::to_string),
            computed_hash: None,
            hash_status: "none".to_string(),
            created_at: now,
            started_at: None,
            completed_at: None,
            updated_at: now,
            protocol: probed.protocol,
        };
        self.db.insert_download(&record)?;
        drop(_naming);
        self.dispatch.notify_one();
        Ok(id)
    }

    pub fn list(&self) -> Result<Vec<DownloadRecord>, QueueError> {
        Ok(self.db.list_downloads()?)
    }

    pub fn chunks(&self, id: DownloadId) -> Result<Vec<ChunkRecord>, QueueError> {
        Ok(self.db.list_chunks(id)?)
    }

    pub fn settings(&self) -> Result<Settings, QueueError> {
        Ok(self.db.get_settings()?)
    }

    /// Validates and saves settings, applying the speed limit and the number of
    /// simultaneous downloads right away. Connection count applies to downloads started
    /// from now on.
    pub async fn save_settings(&self, patch: SettingsPatch) -> Result<Settings, QueueError> {
        let mut settings = self.db.get_settings()?;
        settings.apply(&patch);
        settings.validate().map_err(QueueError::InvalidSettings)?;
        self.db.save_settings(&settings)?;
        self.limiter.set_limit(settings.global_speed_limit);
        self.resize_permits(usize::from(settings.max_active_downloads));
        self.dispatch.notify_one();
        Ok(settings)
    }

    pub fn subscribe_telemetry(&self) -> broadcast::Receiver<TelemetryBatch> {
        self.telemetry_tx.subscribe()
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<QueueEvent> {
        self.events_tx.subscribe()
    }

    fn resize_permits(&self, wanted: usize) {
        let wanted = wanted.max(1);
        let previous = self.max_active.swap(wanted, Ordering::SeqCst);
        if wanted > previous {
            self.permits.add_permits(wanted - previous);
        } else if previous > wanted {
            let excess = previous - wanted;
            let forgotten = self.permits.forget_permits(excess);
            let busy = excess - forgotten;
            if busy > 0 {
                // Running downloads hold the rest: retire their permits as they finish.
                let permits = Arc::clone(&self.permits);
                tokio::spawn(async move {
                    if let Ok(permit) = permits.acquire_many_owned(busy as u32).await {
                        permit.forget();
                    }
                });
            }
        }
    }

    fn record(&self, id: DownloadId) -> Result<DownloadRecord, QueueError> {
        self.db.get_download(id)?.ok_or(QueueError::NotFound)
    }

    /// Hands `request` to a download that is running or starting; false if it is not.
    fn request_if_active(&self, id: DownloadId, request: Request) -> bool {
        match self.active.lock().expect("active poisoned").get_mut(&id) {
            Some(slot) => {
                slot.request(request);
                true
            }
            None => false,
        }
    }

    /// Moves a download along its lifecycle, then tells listeners.
    fn set_state(
        &self,
        id: DownloadId,
        state: DownloadState,
        error: Option<&EngineError>,
    ) -> Result<(), QueueError> {
        self.db.transition_download_state(id, state, error)?;
        self.emit_state(id, state, error.map(|error| error.message.clone()));
        Ok(())
    }

    fn emit_state(&self, id: DownloadId, state: DownloadState, error: Option<String>) {
        self.aggregator
            .lock()
            .expect("aggregator poisoned")
            .set_state(id, state);
        let _ = self
            .events_tx
            .send(QueueEvent::StateChanged { id, state, error });
    }

    fn mark_cancelled(&self, record: &DownloadRecord) -> Result<(), QueueError> {
        self.set_state(record.id, DownloadState::Cancelled, None)?;
        self.db.replace_chunks(record.id, &[])?;
        files::discard_partial(&record.dir, &record.filename)?;
        Ok(())
    }

    fn reset_and_requeue(&self, record: &DownloadRecord) -> Result<(), QueueError> {
        self.db.reset_download(record.id)?;
        files::discard_partial(&record.dir, &record.filename)?;
        self.emit_state(record.id, DownloadState::Queued, None);
        self.dispatch.notify_one();
        Ok(())
    }
}

/// Deletes what a removed download left: always its partial file, and the finished file
/// only when the user asked for it.
fn remove_files(removed: &RemovedFiles) -> std::io::Result<()> {
    files::discard_partial(&removed.dir, &removed.filename)?;
    if removed.delete_file && removed.completed {
        files::remove_if_exists(&removed.dir.join(&removed.filename))?;
    }
    Ok(())
}
