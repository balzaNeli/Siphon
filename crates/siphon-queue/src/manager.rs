use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use siphon_core::engine::{
    DownloadControlHandle, DownloadEngine, DownloadOutcome, EngineEvent, ProgressListener,
};
use siphon_core::filename::unique_filename;
use siphon_core::hash::{hash_file, HashAlgorithm};
use siphon_core::limiter::SpeedLimiter;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::{Chunk, DownloadId, DownloadSpec, DownloadTask, EngineStats, ResumeState};
use siphon_store::db::{Database, StoreError};
use siphon_store::models::{ChunkRecord, ChunkStatus, DownloadRecord, Settings, SettingsPatch};
use tokio::sync::{broadcast, Notify, OwnedSemaphorePermit, Semaphore};
use url::Url;
use uuid::Uuid;

use crate::telemetry::{TelemetryAggregator, TelemetryBatch};

const TELEMETRY_TICK: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy)]
pub struct QueueConfig {
    pub max_active_downloads: u8,
    pub connections_per_download: u16,
    pub min_chunk_bytes: u64,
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
}

impl AddOptions {
    pub fn new(destination_dir: PathBuf) -> Self {
        Self {
            destination_dir,
            expected_hash: None,
            hash_algo: None,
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
    engine: Arc<dyn DownloadEngine>,
    db: Arc<Database>,
    config: QueueConfig,
    limiter: Arc<SpeedLimiter>,
    permits: Arc<Semaphore>,
    active: Mutex<HashMap<DownloadId, DownloadControlHandle>>,
    dispatch: Notify,
    telemetry_tx: broadcast::Sender<TelemetryBatch>,
    events_tx: broadcast::Sender<QueueEvent>,
    aggregator: Mutex<TelemetryAggregator>,
}

impl QueueManager {
    pub fn new(
        engine: Arc<dyn DownloadEngine>,
        db: Arc<Database>,
        config: QueueConfig,
        limiter: Arc<SpeedLimiter>,
    ) -> Self {
        let (telemetry_tx, _) = broadcast::channel(64);
        let (events_tx, _) = broadcast::channel(64);
        let permits = Arc::new(Semaphore::new(usize::from(config.max_active_downloads)));
        Self {
            engine,
            db,
            config,
            limiter,
            permits,
            active: Mutex::new(HashMap::new()),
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

    pub fn recover(&self) -> Result<(), QueueError> {
        for record in self.db.list_downloads()? {
            if matches!(
                record.state,
                DownloadState::Probing | DownloadState::Downloading | DownloadState::Retrying
            ) {
                self.db
                    .update_download_state(record.id, DownloadState::Queued, None)?;
            }
        }
        self.dispatch.notify_one();
        Ok(())
    }

    pub async fn add(&self, url: Url, options: AddOptions) -> Result<DownloadId, QueueError> {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(QueueError::InvalidUrl(url.to_string()));
        }
        let probed = self.engine.probe(&url).await?;
        std::fs::create_dir_all(&options.destination_dir)?;
        let raw_name = probed
            .filename
            .clone()
            .unwrap_or_else(|| "download".to_string());
        let filename = unique_filename(&options.destination_dir, &raw_name);
        let id = Uuid::new_v4();
        let now = now_ms();
        let record = DownloadRecord {
            id,
            url: url.to_string(),
            final_url: Some(probed.final_url.to_string()),
            dir: options.destination_dir,
            filename: filename.clone(),
            category: categorize(&filename).to_string(),
            size_bytes: probed.total_bytes,
            downloaded_bytes: 0,
            etag: probed.etag.clone(),
            last_modified: probed.last_modified.clone(),
            supports_ranges: probed.supports_ranges,
            connections: self.config.connections_per_download,
            state: DownloadState::Queued,
            error_kind: None,
            error_message: None,
            expected_hash: options.expected_hash,
            hash_algo: options.hash_algo.map(algo_str).map(str::to_string),
            computed_hash: None,
            hash_status: "none".to_string(),
            created_at: now,
            started_at: None,
            completed_at: None,
            updated_at: now,
        };
        self.db.insert_download(&record)?;
        self.dispatch.notify_one();
        Ok(id)
    }

    pub async fn pause(&self, id: DownloadId) -> Result<(), QueueError> {
        let control = self
            .active
            .lock()
            .expect("active poisoned")
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.pause();
            return Ok(());
        }
        let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
        if matches!(record.state, DownloadState::Queued | DownloadState::Probing) {
            self.db
                .update_download_state(id, DownloadState::Paused, None)?;
            self.emit_state(id, DownloadState::Paused, None);
        }
        Ok(())
    }

    pub async fn resume(&self, id: DownloadId) -> Result<(), QueueError> {
        let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
        if record.state == DownloadState::Paused {
            self.db
                .update_download_state(id, DownloadState::Queued, None)?;
            self.dispatch.notify_one();
        }
        Ok(())
    }

    pub async fn cancel(&self, id: DownloadId) -> Result<(), QueueError> {
        let control = self
            .active
            .lock()
            .expect("active poisoned")
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.cancel();
            return Ok(());
        }
        let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
        if !record.state.is_terminal() {
            self.db
                .update_download_state(id, DownloadState::Cancelled, None)?;
            self.emit_state(id, DownloadState::Cancelled, None);
        }
        Ok(())
    }

    pub async fn retry(&self, id: DownloadId) -> Result<(), QueueError> {
        let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
        if record.state == DownloadState::Failed {
            self.db
                .update_download_state(id, DownloadState::Queued, None)?;
            self.dispatch.notify_one();
        }
        Ok(())
    }

    /// Clears a failed download's progress and chunks so it can start over from zero.
    pub async fn restart(&self, id: DownloadId) -> Result<(), QueueError> {
        let control = self
            .active
            .lock()
            .expect("active poisoned")
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.cancel();
            return Ok(());
        }
        self.db.reset_download(id)?;
        self.dispatch.notify_one();
        Ok(())
    }

    pub async fn update_url(&self, id: DownloadId, url: Url) -> Result<(), QueueError> {
        self.db.update_download_url(id, url.as_str())?;
        let control = self
            .active
            .lock()
            .expect("active poisoned")
            .get(&id)
            .cloned();
        match control {
            Some(control) => control.update_url(url),
            None => {
                self.db
                    .update_download_state(id, DownloadState::Queued, None)?;
                self.dispatch.notify_one();
            }
        }
        Ok(())
    }

    pub async fn remove(&self, id: DownloadId, delete_file: bool) -> Result<(), QueueError> {
        let control = self
            .active
            .lock()
            .expect("active poisoned")
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.cancel();
        }
        let record = self.db.get_download(id)?;
        self.db.delete_download(id)?;
        self.aggregator
            .lock()
            .expect("aggregator poisoned")
            .remove(id);
        if delete_file {
            if let Some(record) = record {
                let _ = std::fs::remove_file(record.dir.join(&record.filename));
            }
        }
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<(), QueueError> {
        let ids: Vec<DownloadId> = self
            .db
            .list_downloads()?
            .into_iter()
            .filter(|record| !record.state.is_terminal())
            .map(|record| record.id)
            .collect();
        for id in ids {
            self.pause(id).await?;
        }
        Ok(())
    }

    pub async fn resume_all(&self) -> Result<(), QueueError> {
        let ids: Vec<DownloadId> = self
            .db
            .list_downloads()?
            .into_iter()
            .filter(|record| record.state == DownloadState::Paused)
            .map(|record| record.id)
            .collect();
        for id in ids {
            self.resume(id).await?;
        }
        Ok(())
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

    pub fn save_settings(&self, patch: SettingsPatch) -> Result<Settings, QueueError> {
        let mut settings = self.db.get_settings()?;
        settings.apply(&patch);
        self.db.save_settings(&settings)?;
        self.limiter.set_limit(settings.global_speed_limit);
        Ok(settings)
    }

    pub fn subscribe_telemetry(&self) -> broadcast::Receiver<TelemetryBatch> {
        self.telemetry_tx.subscribe()
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<QueueEvent> {
        self.events_tx.subscribe()
    }

    async fn dispatch_loop(self: Arc<Self>) {
        self.dispatch.notify_one();
        loop {
            self.dispatch.notified().await;
            self.spawn_ready();
        }
    }

    fn spawn_ready(self: &Arc<Self>) {
        loop {
            let Ok(permit) = self.permits.clone().try_acquire_owned() else {
                break;
            };
            let next = match self.db.list_downloads() {
                Ok(records) => records
                    .into_iter()
                    .filter(|record| record.state == DownloadState::Queued)
                    .min_by_key(|record| record.created_at),
                Err(_) => break,
            };
            let Some(record) = next else {
                break;
            };
            if self
                .db
                .update_download_state(record.id, DownloadState::Probing, None)
                .is_err()
            {
                break;
            }
            let manager = Arc::clone(self);
            tokio::spawn(async move { manager.run_download(record.id, permit).await });
        }
    }

    async fn telemetry_loop(self: Arc<Self>) {
        let mut ticker = tokio::time::interval(TELEMETRY_TICK);
        loop {
            ticker.tick().await;
            let batch = self
                .aggregator
                .lock()
                .expect("aggregator poisoned")
                .snapshot(Instant::now());
            let _ = self.telemetry_tx.send(batch);
        }
    }

    async fn run_download(self: Arc<Self>, id: DownloadId, _permit: OwnedSemaphorePermit) {
        if let Err(error) = self.download_inner(id).await {
            let engine_error = match &error {
                QueueError::Engine(engine_error) => engine_error.clone(),
                other => EngineError::new(ErrorKind::Network, other.to_string()),
            };
            let _ = self
                .db
                .update_download_state(id, DownloadState::Failed, Some(&engine_error));
            self.emit_state(id, DownloadState::Failed, Some(engine_error.message));
        }
        self.active.lock().expect("active poisoned").remove(&id);
        self.dispatch.notify_one();
    }

    async fn download_inner(self: &Arc<Self>, id: DownloadId) -> Result<(), QueueError> {
        let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
        let url = Url::parse(&record.url)
            .map_err(|error| QueueError::InvalidUrl(format!("{}: {error}", record.url)))?;
        let spec = DownloadSpec {
            id,
            url,
            destination_dir: record.dir.clone(),
            filename: record.filename.clone(),
            connections: record.connections,
        };
        let resume = self.resume_state(&record)?;
        if let Some(state) = &resume {
            let completed: u64 = state
                .chunks
                .iter()
                .filter(|chunk| chunk.downloaded >= chunk.end.saturating_sub(chunk.start))
                .map(|chunk| chunk.end - chunk.start)
                .sum();
            if completed >= state.total_bytes {
                return self
                    .handle_outcome(
                        id,
                        DownloadOutcome {
                            downloaded_bytes: completed,
                            state: DownloadState::Completed,
                            resume: None,
                            stats: EngineStats::default(),
                        },
                    )
                    .await;
            }
        }
        let total = record.size_bytes;

        let listener: ProgressListener = {
            let manager = Arc::clone(self);
            Arc::new(move |event| manager.on_engine_event(id, total, event))
        };

        let handle = self
            .engine
            .start(DownloadTask { spec, resume }, listener)
            .await?;
        self.active
            .lock()
            .expect("active poisoned")
            .insert(id, handle.control());

        let outcome = handle.wait().await;
        self.active.lock().expect("active poisoned").remove(&id);

        match outcome {
            Ok(outcome) => self.handle_outcome(id, outcome).await,
            Err(error) if error.kind == ErrorKind::AuthExpired => {
                self.db
                    .update_download_state(id, DownloadState::AwaitingUrl, Some(&error))?;
                self.emit_state(id, DownloadState::AwaitingUrl, Some(error.message));
                Ok(())
            }
            Err(error) => {
                self.db
                    .update_download_state(id, DownloadState::Failed, Some(&error))?;
                self.emit_state(id, DownloadState::Failed, Some(error.message));
                Ok(())
            }
        }
    }

    fn on_engine_event(&self, id: DownloadId, total: Option<u64>, event: EngineEvent) {
        match event {
            EngineEvent::Progress {
                downloaded_bytes,
                active_connections,
            } => {
                self.aggregator.lock().expect("aggregator poisoned").update(
                    id,
                    DownloadState::Downloading,
                    downloaded_bytes,
                    total,
                    active_connections,
                    Instant::now(),
                );
            }
            EngineEvent::Chunks(chunks) => {
                let _ = self.db.replace_chunks(id, &chunk_records(&chunks));
                let downloaded: u64 = chunks.iter().map(|chunk| chunk.downloaded).sum();
                let _ = self.db.update_download_progress(id, downloaded, now_ms());
            }
            EngineEvent::State(state) => {
                self.aggregator
                    .lock()
                    .expect("aggregator poisoned")
                    .set_state(id, state);
                self.emit_state(id, state, None);
            }
            EngineEvent::Error(error) => {
                self.emit_state(id, DownloadState::Failed, Some(error.message));
            }
        }
    }

    async fn handle_outcome(
        self: &Arc<Self>,
        id: DownloadId,
        outcome: DownloadOutcome,
    ) -> Result<(), QueueError> {
        match outcome.state {
            DownloadState::Completed => {
                self.db
                    .update_download_progress(id, outcome.downloaded_bytes, now_ms())?;
                let record = self.db.get_download(id)?.ok_or(QueueError::NotFound)?;
                let verify_by_default = self
                    .db
                    .get_settings()
                    .map(|settings| settings.verify_hash_by_default)
                    .unwrap_or(self.config.verify_hash_by_default);
                if verify_by_default || record.expected_hash.is_some() {
                    self.db
                        .update_download_state(id, DownloadState::Verifying, None)?;
                    let algorithm = record
                        .hash_algo
                        .as_deref()
                        .map(algo_from_str)
                        .unwrap_or(HashAlgorithm::Sha256);
                    let path = record.dir.join(&record.filename);
                    let computed = tokio::task::spawn_blocking(move || hash_file(&path, algorithm))
                        .await
                        .map_err(|join| {
                            EngineError::new(ErrorKind::Network, format!("hash task: {join}"))
                        })??;
                    let status = match record.expected_hash.as_deref() {
                        Some(expected) if !computed.eq_ignore_ascii_case(expected) => "mismatch",
                        _ => "verified",
                    };
                    self.db.set_hash_result(id, Some(&computed), status)?;
                    if status == "mismatch" {
                        let error = EngineError::new(
                            ErrorKind::ResourceChanged,
                            "hash doesn't match the expected value",
                        );
                        self.db
                            .update_download_state(id, DownloadState::Failed, Some(&error))?;
                        self.emit_state(id, DownloadState::Failed, Some(error.message));
                        return Ok(());
                    }
                }
                self.db
                    .update_download_state(id, DownloadState::Completed, None)?;
                self.emit_state(id, DownloadState::Completed, None);
            }
            DownloadState::Paused => {
                if let Some(resume) = &outcome.resume {
                    self.db.replace_chunks(id, &chunk_records(&resume.chunks))?;
                }
                self.db
                    .update_download_state(id, DownloadState::Paused, None)?;
                self.emit_state(id, DownloadState::Paused, None);
            }
            DownloadState::Cancelled => {
                self.db
                    .update_download_state(id, DownloadState::Cancelled, None)?;
                self.emit_state(id, DownloadState::Cancelled, None);
            }
            _ => {}
        }
        Ok(())
    }

    fn resume_state(&self, record: &DownloadRecord) -> Result<Option<ResumeState>, QueueError> {
        let chunks = self.db.list_chunks(record.id)?;
        if chunks.is_empty() {
            return Ok(None);
        }
        if !record.dir.join(&record.filename).exists() {
            self.db.replace_chunks(record.id, &[])?;
            return Ok(None);
        }
        let total_bytes = record
            .size_bytes
            .unwrap_or_else(|| chunks.iter().map(|chunk| chunk.end).max().unwrap_or(0));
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

    fn emit_state(&self, id: DownloadId, state: DownloadState, error: Option<String>) {
        let _ = self
            .events_tx
            .send(QueueEvent::StateChanged { id, state, error });
    }
}

fn chunk_records(chunks: &[Chunk]) -> Vec<ChunkRecord> {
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

fn algo_str(algorithm: HashAlgorithm) -> &'static str {
    match algorithm {
        HashAlgorithm::Sha256 => "sha256",
        HashAlgorithm::Md5 => "md5",
    }
}

fn algo_from_str(value: &str) -> HashAlgorithm {
    match value {
        "md5" => HashAlgorithm::Md5,
        _ => HashAlgorithm::Sha256,
    }
}

fn categorize(filename: &str) -> &'static str {
    let extension = std::path::Path::new(filename)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" => "archives",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "mp3" | "wav" | "flac" | "m4a" => "media",
        "exe" | "msi" | "dmg" | "appimage" | "deb" | "rpm" | "apk" => "software",
        "pdf" | "docx" | "txt" | "md" | "csv" | "json" | "xml" => "documents",
        _ => "other",
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}
