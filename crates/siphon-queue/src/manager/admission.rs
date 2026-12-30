//! Admitting a new download: validate the source, probe it and insert the queued record.

use std::path::Path;

use siphon_core::protocol::{is_supported_scheme, MediaFormat, Protocol, SourceKind};
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;
use siphon_store::models::DownloadRecord;
use url::Url;
use uuid::Uuid;

use super::util::{algo_str, normalize_expected_hash, now_ms};
use super::{files, AddOptions, QueueError, QueueManager};

impl QueueManager {
    pub async fn add(&self, url: Url, options: AddOptions) -> Result<DownloadId, QueueError> {
        if !is_supported_scheme(&url) {
            return Err(QueueError::InvalidUrl(url.to_string()));
        }
        let (expected_hash, hash_algo) =
            normalize_expected_hash(options.expected_hash, options.hash_algo)?;
        // A chosen format only makes sense for a page yt-dlp captures.
        let kind = match options.media_format {
            Some(_) if !matches!(url.scheme(), "http" | "https") => {
                return Err(QueueError::InvalidUrl(format!(
                    "MP3/MP4 só vale para links de vídeo http(s): {url}"
                )));
            }
            Some(_) => SourceKind::Media,
            None => options.kind,
        };
        let probed = self.engines.probe(&url, kind).await?;
        if probed.protocol != Protocol::Http && expected_hash.is_some() {
            return Err(QueueError::InvalidHash(
                "o checksum só pode ser conferido em downloads HTTP".into(),
            ));
        }
        std::fs::create_dir_all(&options.destination_dir)?;
        let mut raw_name = probed
            .filename
            .clone()
            .unwrap_or_else(|| "download".to_string());
        if let Some(format) = options.media_format {
            raw_name = with_format_extension(&raw_name, format);
        }
        let connections = self
            .db
            .get_settings()
            .map(|settings| settings.connections_per_download)
            .unwrap_or(self.config.connections_per_download);

        let id = Uuid::new_v4();
        let now = now_ms();
        let _naming = self.naming.lock().unwrap_or_else(siphon_core::recover_lock);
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
            media_format: options.media_format,
        };
        self.db.insert_download(&record)?;
        drop(_naming);
        self.dispatch.notify_one();
        Ok(id)
    }
}

/// `Title.webm` → `Title.mp3`: the name the capture will end with.
fn with_format_extension(name: &str, format: MediaFormat) -> String {
    Path::new(name)
        .with_extension(format.as_str())
        .to_string_lossy()
        .into_owned()
}
