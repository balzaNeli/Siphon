use std::path::PathBuf;

use url::Url;

pub type DownloadId = uuid::Uuid;

#[derive(Debug, Clone)]
pub struct DownloadSpec {
    pub id: DownloadId,
    pub url: Url,
    pub destination_dir: PathBuf,
    pub filename: String,
    pub connections: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub final_url: Url,
    pub filename: Option<String>,
    pub total_bytes: Option<u64>,
    pub supports_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// A byte range `[start, end)` of a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeState {
    pub total_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub chunks: Vec<Chunk>,
}

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub spec: DownloadSpec,
    pub resume: Option<ResumeState>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EngineStats {
    pub steals: u32,
    pub retries: u32,
}
