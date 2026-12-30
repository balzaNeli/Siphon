//! The end of a successful download: optional checksum, then the rename to the final name.

use siphon_core::hash::{hash_file, HashAlgorithm};
use siphon_core::protocol::Protocol;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;
use siphon_store::models::DownloadRecord;

use super::files;
use super::util::{algo_from_str, now_ms};
use super::{QueueError, QueueManager};

impl QueueManager {
    /// Verifies (when asked), moves the `.part` to its final name and marks it completed.
    pub(super) async fn finish_completed(
        &self,
        id: DownloadId,
        downloaded: u64,
    ) -> Result<(), QueueError> {
        self.db.update_download_progress(id, downloaded, now_ms())?;
        let Some(record) = self.db.get_download(id)? else {
            return Ok(());
        };
        let verify_by_default = self
            .db
            .get_settings()
            .map(|settings| settings.verify_hash_by_default)
            .unwrap_or(self.config.verify_hash_by_default);
        // Torrents verify every piece themselves; media captures have no reference hash.
        let verifiable = record.protocol == Protocol::Http;
        if verifiable && (verify_by_default || record.expected_hash.is_some()) {
            self.set_state(id, DownloadState::Verifying, None)?;
            if !self.verify(&record).await? {
                return Ok(());
            }
        }
        let filename = files::finalize(&self.db, &record)?;
        if filename != record.filename {
            self.db.update_download_filename(id, &filename)?;
        }
        self.set_state(id, DownloadState::Completed, None)
    }

    /// Hashes the finished partial file. On mismatch the download fails and its chunks
    /// are cleared, so a retry fetches the file again instead of re-checking the bad one.
    pub(super) async fn verify(&self, record: &DownloadRecord) -> Result<bool, QueueError> {
        let algorithm = record
            .hash_algo
            .as_deref()
            .map(algo_from_str)
            .unwrap_or(HashAlgorithm::Sha256);
        let part = files::part_path(&record.dir, &record.filename);
        let path = if part.exists() {
            part
        } else {
            record.dir.join(&record.filename)
        };
        let path_to_hash = path.clone();
        let computed = tokio::task::spawn_blocking(move || hash_file(&path_to_hash, algorithm))
            .await
            .map_err(|join| EngineError::new(ErrorKind::Storage, format!("hash task: {join}")))??;
        let matches = record
            .expected_hash
            .as_deref()
            .is_none_or(|expected| computed.eq_ignore_ascii_case(expected));
        let status = if matches { "verified" } else { "mismatch" };
        self.db
            .set_hash_result(record.id, Some(&computed), status)?;
        if !matches {
            if let Err(err) = std::fs::remove_file(&path) {
                if err.kind() != std::io::ErrorKind::NotFound {
                    eprintln!(
                        "siphon: failed to remove mismatched file {}: {err}",
                        path.display()
                    );
                }
            }
            self.db.replace_chunks(record.id, &[])?;
            self.db.update_download_progress(record.id, 0, now_ms())?;
            let error = EngineError::new(
                ErrorKind::ResourceChanged,
                "O hash não corresponde ao valor esperado",
            );
            self.set_state(record.id, DownloadState::Failed, Some(&error))?;
        }
        Ok(matches)
    }
}
