use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use siphon_core::hash::HashAlgorithm;
use siphon_core::protocol::{MediaFormat, Protocol, SourceKind};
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
    pub protocol: Protocol,
    pub media_format: Option<MediaFormat>,
    pub created_at: i64,
}

/// Where a download comes from, as shown under its name.
fn source_label(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(url) if url.scheme() == "magnet" => "magnet".into(),
        Ok(url) if url.scheme() == "file" => "arquivo .torrent".into(),
        Ok(url) => url.host_str().map(str::to_string).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

impl DownloadView {
    pub fn from_record(record: &DownloadRecord) -> Self {
        let host = source_label(&record.url);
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
            protocol: record.protocol,
            media_format: record.media_format,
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
            protocol: Protocol::Http,
            media_format: None,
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
    #[serde(default)]
    pub kind: SourceKind,
    #[serde(default)]
    pub media_format: Option<MediaFormat>,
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
            kind: self.kind,
            media_format: self.media_format,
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
        assert_eq!(json["protocol"], "http");
        assert_eq!(json["mediaFormat"], serde_json::Value::Null);
        assert!(json.get("total_bytes").is_none());
    }

    #[test]
    fn serializes_add_options_in_camel_case() {
        let options = AddOptions {
            destination_dir: Some("C:/dl".into()),
            expected_hash: Some("abc".into()),
            hash_algo: Some(HashAlgorithm::Sha256),
            kind: SourceKind::Media,
            media_format: Some(MediaFormat::Mp3),
        };
        let json = serde_json::to_value(&options).unwrap();
        assert_eq!(json["kind"], "media");
        assert_eq!(json["mediaFormat"], "mp3");
        assert_eq!(json["destinationDir"], "C:/dl");
        assert_eq!(json["expectedHash"], "abc");
        assert_eq!(json["hashAlgo"], "sha256");
    }

    #[test]
    fn add_options_default_to_automatic_detection() {
        let options: AddOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(options.kind, SourceKind::Auto);
        assert_eq!(options.media_format, None);
        let chosen: AddOptions = serde_json::from_str(r#"{"mediaFormat":"mp4"}"#).unwrap();
        assert_eq!(
            chosen.into_queue("d".into()).media_format,
            Some(MediaFormat::Mp4)
        );
    }

    #[test]
    fn labels_the_source_of_each_protocol() {
        assert_eq!(
            source_label("https://cdn.example.com/a.zip"),
            "cdn.example.com"
        );
        assert_eq!(source_label("magnet:?xt=urn:btih:abc"), "magnet");
        assert_eq!(source_label("file:///tmp/a.torrent"), "arquivo .torrent");
    }
}
