use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;

const EWMA_ALPHA: f64 = 0.3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTelemetry {
    pub id: DownloadId,
    pub state: DownloadState,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub active_connections: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryTotals {
    pub down_bps: u64,
    pub up_bps: u64,
    pub active_connections: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryBatch {
    pub downloads: Vec<DownloadTelemetry>,
    pub totals: TelemetryTotals,
}

struct Sample {
    has_speed: bool,
    last_bytes: u64,
    current_bytes: u64,
    last_at: Instant,
    speed_ewma: f64,
    state: DownloadState,
    total_bytes: Option<u64>,
    active_connections: u16,
    upload: Option<UploadSample>,
}

/// Upload counter of a peer-to-peer download and its smoothed rate.
struct UploadSample {
    last_bytes: u64,
    last_at: Instant,
    speed_ewma: f64,
}

#[derive(Default)]
pub struct TelemetryAggregator {
    samples: HashMap<DownloadId, Sample>,
}

impl TelemetryAggregator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(
        &mut self,
        id: DownloadId,
        state: DownloadState,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        active_connections: u16,
        now: Instant,
    ) {
        self.record(
            id,
            Some(state),
            downloaded_bytes,
            total_bytes,
            active_connections,
            now,
        );
    }

    /// Records progress without touching the state: progress can arrive just after a
    /// state change and must not flip a paused or failed download back to downloading.
    pub fn update_progress(
        &mut self,
        id: DownloadId,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        active_connections: u16,
        now: Instant,
    ) {
        self.record(
            id,
            None,
            downloaded_bytes,
            total_bytes,
            active_connections,
            now,
        );
    }

    fn record(
        &mut self,
        id: DownloadId,
        state: Option<DownloadState>,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
        active_connections: u16,
        now: Instant,
    ) {
        let entry = self.samples.entry(id).or_insert_with(|| Sample {
            has_speed: false,
            last_bytes: downloaded_bytes,
            current_bytes: downloaded_bytes,
            last_at: now,
            speed_ewma: 0.0,
            state: state.unwrap_or(DownloadState::Downloading),
            total_bytes,
            active_connections,
            upload: None,
        });
        let elapsed = now.saturating_duration_since(entry.last_at);
        if !elapsed.is_zero() {
            let instant =
                downloaded_bytes.saturating_sub(entry.last_bytes) as f64 / elapsed.as_secs_f64();
            entry.speed_ewma = if entry.has_speed {
                EWMA_ALPHA * instant + (1.0 - EWMA_ALPHA) * entry.speed_ewma
            } else {
                instant
            };
            entry.has_speed = true;
            entry.last_bytes = downloaded_bytes;
            entry.last_at = now;
        }
        entry.current_bytes = downloaded_bytes;
        if let Some(state) = state {
            entry.state = state;
        }
        entry.total_bytes = total_bytes;
        entry.active_connections = active_connections;
    }

    /// Records the bytes a download has sent to peers so far.
    pub fn update_upload(&mut self, id: DownloadId, uploaded_bytes: u64, now: Instant) {
        let Some(sample) = self.samples.get_mut(&id) else {
            return;
        };
        match &mut sample.upload {
            None => {
                sample.upload = Some(UploadSample {
                    last_bytes: uploaded_bytes,
                    last_at: now,
                    speed_ewma: 0.0,
                })
            }
            Some(upload) => {
                let elapsed = now.saturating_duration_since(upload.last_at);
                if elapsed.is_zero() {
                    return;
                }
                let instant =
                    uploaded_bytes.saturating_sub(upload.last_bytes) as f64 / elapsed.as_secs_f64();
                upload.speed_ewma = EWMA_ALPHA * instant + (1.0 - EWMA_ALPHA) * upload.speed_ewma;
                upload.last_bytes = uploaded_bytes;
                upload.last_at = now;
            }
        }
    }

    pub fn remove(&mut self, id: DownloadId) {
        self.samples.remove(&id);
    }

    pub fn set_state(&mut self, id: DownloadId, state: DownloadState) {
        if let Some(sample) = self.samples.get_mut(&id) {
            if sample.state != state {
                // A new phase starts a new speed measurement.
                sample.has_speed = false;
                sample.speed_ewma = 0.0;
                sample.upload = None;
            }
            sample.state = state;
            if state != DownloadState::Downloading {
                sample.active_connections = 0;
            }
        }
    }

    pub fn snapshot(&mut self, _now: Instant) -> TelemetryBatch {
        let mut downloads = Vec::with_capacity(self.samples.len());
        let mut totals = TelemetryTotals::default();
        for (id, sample) in &self.samples {
            let (speed_bps, eta_seconds) = if sample.state == DownloadState::Downloading {
                let speed = sample.speed_ewma.max(0.0).round() as u64;
                let eta = match (sample.total_bytes, speed) {
                    (Some(total), speed) if speed > 0 => {
                        Some(total.saturating_sub(sample.current_bytes).div_ceil(speed))
                    }
                    _ => None,
                };
                (speed, eta)
            } else {
                (0, None)
            };
            if sample.state == DownloadState::Downloading {
                totals.down_bps += speed_bps;
                totals.up_bps += sample
                    .upload
                    .as_ref()
                    .map(|upload| upload.speed_ewma.max(0.0).round() as u64)
                    .unwrap_or(0);
                totals.active_connections += sample.active_connections;
            }
            downloads.push(DownloadTelemetry {
                id: *id,
                state: sample.state,
                downloaded_bytes: sample.current_bytes,
                total_bytes: sample.total_bytes,
                speed_bps,
                eta_seconds,
                active_connections: sample.active_connections,
            });
        }
        downloads.sort_by_key(|download| download.id);
        // Stopped downloads are reported once with their final numbers, then dropped so
        // the batch does not grow with every download ever started.
        self.samples.retain(|_, sample| is_live(sample.state));
        TelemetryBatch { downloads, totals }
    }
}

fn is_live(state: DownloadState) -> bool {
    matches!(
        state,
        DownloadState::Probing
            | DownloadState::Downloading
            | DownloadState::Retrying
            | DownloadState::AwaitingUrl
            | DownloadState::Verifying
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use siphon_core::state::DownloadState;
    use uuid::Uuid;

    use super::*;

    #[test]
    fn sums_upload_speed_of_downloading_items() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update(id, DownloadState::Downloading, 0, None, 5, t0);
        agg.update_upload(id, 1000, t0);
        agg.update_upload(id, 3000, t0 + Duration::from_secs(1));
        let batch = agg.snapshot(t0 + Duration::from_secs(1));
        assert_eq!(batch.totals.up_bps, 600, "smoothed from 0 towards 2000 B/s");

        agg.set_state(id, DownloadState::Paused);
        assert_eq!(agg.snapshot(t0 + Duration::from_secs(2)).totals.up_bps, 0);
    }

    #[test]
    fn computes_speed_eta_and_totals() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update(id, DownloadState::Downloading, 0, Some(1000), 2, t0);
        agg.update(
            id,
            DownloadState::Downloading,
            500,
            Some(1000),
            2,
            t0 + Duration::from_secs(1),
        );
        let batch = agg.snapshot(t0 + Duration::from_secs(1));
        assert_eq!(batch.downloads[0].speed_bps, 500);
        assert_eq!(batch.downloads[0].eta_seconds, Some(1));
        assert_eq!(batch.totals.down_bps, 500);
        assert_eq!(batch.totals.active_connections, 2);
    }

    #[test]
    fn state_changes_stop_reporting_stale_speed() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update(id, DownloadState::Downloading, 0, Some(1000), 2, t0);
        agg.update(
            id,
            DownloadState::Downloading,
            500,
            Some(1000),
            2,
            t0 + Duration::from_secs(1),
        );
        agg.set_state(id, DownloadState::Completed);
        let batch = agg.snapshot(t0 + Duration::from_secs(1));
        assert_eq!(batch.downloads[0].state, DownloadState::Completed);
        assert_eq!(batch.downloads[0].speed_bps, 0);
        assert_eq!(batch.totals.down_bps, 0);
    }

    #[test]
    fn excludes_non_downloading_states_from_totals() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update(id, DownloadState::Paused, 100, Some(1000), 0, t0);
        agg.update(
            id,
            DownloadState::Paused,
            100,
            Some(1000),
            0,
            t0 + Duration::from_secs(1),
        );
        let batch = agg.snapshot(t0 + Duration::from_secs(1));
        assert_eq!(batch.totals.down_bps, 0);
        assert_eq!(batch.downloads[0].eta_seconds, None);
    }

    #[test]
    fn progress_does_not_override_a_stopped_state() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update_progress(id, 100, Some(1000), 2, t0);
        agg.set_state(id, DownloadState::AwaitingUrl);
        agg.update_progress(id, 100, Some(1000), 0, t0 + Duration::from_secs(1));
        let batch = agg.snapshot(t0 + Duration::from_secs(1));
        assert_eq!(batch.downloads[0].state, DownloadState::AwaitingUrl);
        assert_eq!(batch.totals.down_bps, 0);
    }

    #[test]
    fn stopped_downloads_are_reported_once_then_dropped() {
        let t0 = Instant::now();
        let mut agg = TelemetryAggregator::new();
        let id = Uuid::new_v4();
        agg.update_progress(id, 100, Some(1000), 2, t0);
        agg.set_state(id, DownloadState::Failed);
        assert_eq!(agg.snapshot(t0).downloads.len(), 1);
        assert!(agg.snapshot(t0).downloads.is_empty());
    }
}
