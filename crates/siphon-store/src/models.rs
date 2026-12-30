use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use siphon_core::protocol::{MediaFormat, Protocol};
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRecord {
    pub id: DownloadId,
    pub url: String,
    pub final_url: Option<String>,
    pub dir: PathBuf,
    pub filename: String,
    pub category: String,
    pub size_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub supports_ranges: bool,
    pub connections: u16,
    pub state: DownloadState,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub expected_hash: Option<String>,
    pub hash_algo: Option<String>,
    pub computed_hash: Option<String>,
    pub hash_status: String,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub updated_at: i64,
    pub protocol: Protocol,
    /// Media captures only: MP4 or MP3 as the user chose (`None` = best quality as is).
    pub media_format: Option<MediaFormat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkStatus {
    Pending,
    Active,
    Done,
}

impl ChunkStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Done => "done",
        }
    }
}

impl FromStr for ChunkStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "active" => Ok(Self::Active),
            "done" => Ok(Self::Done),
            other => Err(format!("invalid chunk status: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkRecord {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub status: ChunkStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub max_active_downloads: u8,
    pub connections_per_download: u16,
    pub global_speed_limit: Option<u64>,
    pub clipboard_monitoring: bool,
    pub verify_hash_by_default: bool,
    pub open_folder_on_complete: bool,
    /// yt-dlp executable; `None` searches the PATH.
    pub yt_dlp_path: Option<PathBuf>,
    /// FFmpeg executable; `None` searches the PATH.
    pub ffmpeg_path: Option<PathBuf>,
    /// Ask the router to forward the BitTorrent listening port via UPnP. Applied on next app start.
    pub torrent_port_forwarding: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            max_active_downloads: 3,
            connections_per_download: 8,
            global_speed_limit: None,
            clipboard_monitoring: true,
            verify_hash_by_default: false,
            open_folder_on_complete: true,
            yt_dlp_path: None,
            ffmpeg_path: None,
            torrent_port_forwarding: false,
        }
    }
}

pub const MAX_ACTIVE_DOWNLOADS_RANGE: std::ops::RangeInclusive<u8> = 1..=10;
pub const CONNECTIONS_RANGE: std::ops::RangeInclusive<u16> = 1..=32;

impl Settings {
    /// Rejects values that would stall or break the queue (for instance zero slots).
    pub fn validate(&self) -> Result<(), String> {
        if !MAX_ACTIVE_DOWNLOADS_RANGE.contains(&self.max_active_downloads) {
            return Err(format!(
                "downloads simultâneos deve estar entre {} e {}",
                MAX_ACTIVE_DOWNLOADS_RANGE.start(),
                MAX_ACTIVE_DOWNLOADS_RANGE.end()
            ));
        }
        if !CONNECTIONS_RANGE.contains(&self.connections_per_download) {
            return Err(format!(
                "conexões por download deve estar entre {} e {}",
                CONNECTIONS_RANGE.start(),
                CONNECTIONS_RANGE.end()
            ));
        }
        if self.download_dir.as_os_str().is_empty() {
            return Err("a pasta de downloads não pode ficar vazia".into());
        }
        if !self.download_dir.is_absolute() {
            return Err("a pasta de downloads deve ser um caminho absoluto".into());
        }
        if self.global_speed_limit == Some(0) {
            return Err(
                "o limite de velocidade deve ser maior que zero ou vazio (ilimitado)".into(),
            );
        }
        Ok(())
    }

    /// Clamps stored values into their valid ranges, so a bad value saved by an older
    /// version can never stall the queue.
    pub fn normalized(mut self) -> Self {
        self.max_active_downloads = self.max_active_downloads.clamp(
            *MAX_ACTIVE_DOWNLOADS_RANGE.start(),
            *MAX_ACTIVE_DOWNLOADS_RANGE.end(),
        );
        self.connections_per_download = self
            .connections_per_download
            .clamp(*CONNECTIONS_RANGE.start(), *CONNECTIONS_RANGE.end());
        self.global_speed_limit = self.global_speed_limit.filter(|limit| *limit > 0);
        if self.download_dir.as_os_str().is_empty() {
            self.download_dir = default_download_dir();
        }
        self
    }

    pub fn apply(&mut self, patch: &SettingsPatch) {
        if let Some(value) = &patch.download_dir {
            self.download_dir = value.clone();
        }
        if let Some(value) = patch.max_active_downloads {
            self.max_active_downloads = value;
        }
        if let Some(value) = patch.connections_per_download {
            self.connections_per_download = value;
        }
        if let Some(value) = patch.global_speed_limit {
            self.global_speed_limit = value.filter(|limit| *limit > 0);
        }
        if let Some(value) = patch.clipboard_monitoring {
            self.clipboard_monitoring = value;
        }
        if let Some(value) = patch.verify_hash_by_default {
            self.verify_hash_by_default = value;
        }
        if let Some(value) = patch.open_folder_on_complete {
            self.open_folder_on_complete = value;
        }
        if let Some(value) = &patch.yt_dlp_path {
            self.yt_dlp_path = non_blank(value);
        }
        if let Some(value) = &patch.ffmpeg_path {
            self.ffmpeg_path = non_blank(value);
        }
        if let Some(value) = patch.torrent_port_forwarding {
            self.torrent_port_forwarding = value;
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub download_dir: Option<PathBuf>,
    pub max_active_downloads: Option<u8>,
    pub connections_per_download: Option<u16>,
    /// Absent: keep the current limit. `null`: remove the limit. Number: set it.
    #[serde(default, deserialize_with = "present_value")]
    pub global_speed_limit: Option<Option<u64>>,
    pub clipboard_monitoring: Option<bool>,
    pub verify_hash_by_default: Option<bool>,
    pub open_folder_on_complete: Option<bool>,
    /// Absent: keep. `null` or blank: search the PATH. Path: use it.
    #[serde(default, deserialize_with = "present_value")]
    pub yt_dlp_path: Option<Option<PathBuf>>,
    #[serde(default, deserialize_with = "present_value")]
    pub ffmpeg_path: Option<Option<PathBuf>>,
    pub torrent_port_forwarding: Option<bool>,
}

fn non_blank(path: &Option<PathBuf>) -> Option<PathBuf> {
    path.as_ref()
        .map(|path| PathBuf::from(path.to_string_lossy().trim()))
        .filter(|path| !path.as_os_str().is_empty())
}

fn default_download_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let path = PathBuf::from(home);
        if path.is_absolute() {
            return path.join("Downloads");
        }
    }
    std::env::temp_dir().join("SiphonDownloads")
}

/// Distinguishes a field sent as `null` (`Some(None)`) from a missing one (`None`),
/// which plain `Option<Option<T>>` cannot: serde turns both into `None`.
fn present_value<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
