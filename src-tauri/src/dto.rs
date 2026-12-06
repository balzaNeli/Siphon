use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use siphon_core::hash::HashAlgorithm;
use siphon_core::state::DownloadState;
use siphon_queue::manager::AddOptions as QueueAddOptions;
use siphon_store::models::{ChunkRecord, DownloadRecord};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadView {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub host: String,
    pub category: String,
    pub state: DownloadState,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub active_connections: u16,
    pub hash_status: String,
    pub dir: String,
    pub computed_hash: Option<String>,
    pub hash_algo: Option<String>,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub created_at: i64,
}

impl DownloadView {
    pub fn from_record(record: &DownloadRecord) -> Self {
        let host = url::Url::parse(&record.url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_string))
            .unwrap_or_default();
        Self {
            id: record.id.to_string(),
            filename: record.filename.clone(),
            url: record.url.clone(),
            host,
            category: record.category.clone(),
            state: record.state,
            total_bytes: record.size_bytes,
            downloaded_bytes: record.downloaded_bytes,
            speed_bps: 0,
            eta_seconds: None,
            active_connections: 0,
            hash_status: record.hash_status.clone(),
            dir: record.dir.to_string_lossy().to_string(),
            computed_hash: record.computed_hash.clone(),
            hash_algo: record.hash_algo.clone(),
            error_kind: record.error_kind.clone(),
            error_message: record.error_message.clone(),
            created_at: record.created_at,
        }
    }

    #[cfg(test)]
    pub fn fixture() -> Self {
        Self {
            id: "d1".into(),
            filename: "file.zip".into(),
            url: "https://example.com/file.zip".into(),
            host: "example.com".into(),
            category: "archives".into(),
            state: DownloadState::Downloading,
            total_bytes: Some(1024),
            downloaded_bytes: 512,
            speed_bps: 0,
            eta_seconds: None,
            active_connections: 0,
            hash_status: "none".into(),
            dir: "C:/Downloads".into(),
            computed_hash: None,
            hash_algo: Some("sha256".into()),
            error_kind: Some("Network".into()),
            error_message: Some("connection reset".into()),
            created_at: 1,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddOptions {
    pub destination_dir: Option<String>,
    pub expected_hash: Option<String>,
    pub hash_algo: Option<HashAlgorithm>,
}

impl AddOptions {
    pub fn into_queue(self, default_dir: PathBuf) -> QueueAddOptions {
        QueueAddOptions {
            destination_dir: self
                .destination_dir
                .map(PathBuf::from)
                .unwrap_or(default_dir),
            expected_hash: self.expected_hash,
            hash_algo: self.hash_algo,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkView {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub status: String,
}

impl From<&ChunkRecord> for ChunkView {
    fn from(chunk: &ChunkRecord) -> Self {
        Self {
            index: chunk.index,
            start: chunk.start,
            end: chunk.end,
            downloaded: chunk.downloaded,
            status: chunk.status.as_str().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateEvent {
    pub id: String,
    pub state: DownloadState,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use siphon_core::hash::HashAlgorithm;

    #[test]
    fn serializes_download_view_in_camel_case() {
        let view = DownloadView::fixture();
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["totalBytes"], 1024);
        assert_eq!(json["downloadedBytes"], 512);
        assert_eq!(json["state"], "downloading");
        assert_eq!(json["dir"], "C:/Downloads");
        assert_eq!(json["hashAlgo"], "sha256");
        assert_eq!(json["errorMessage"], "connection reset");
        assert!(json.get("total_bytes").is_none());
    }

    #[test]
    fn serializes_add_options_in_camel_case() {
        let options = AddOptions {
            destination_dir: Some("C:/dl".into()),
            expected_hash: Some("abc".into()),
            hash_algo: Some(HashAlgorithm::Sha256),
        };
        let json = serde_json::to_value(&options).unwrap();
        assert_eq!(json["destinationDir"], "C:/dl");
        assert_eq!(json["expectedHash"], "abc");
        assert_eq!(json["hashAlgo"], "sha256");
    }
}
