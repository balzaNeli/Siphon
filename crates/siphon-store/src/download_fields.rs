//! Updates of single fields of a download (name, size, url, progress, hash result).

use std::path::Path;

use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::db::{now_ms, Database, StoreError};

impl Database {
    /// Records when the first byte arrived; later calls keep the original time.
    pub fn mark_started(&self, id: Uuid) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE downloads SET started_at = COALESCE(started_at, ?2) WHERE id = ?1",
                params![id.to_string(), now_ms()],
            )?;
            Ok(())
        })
    }

    pub fn update_download_filename(&self, id: Uuid, filename: &str) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET filename = ?2, updated_at = ?3 WHERE id = ?1",
                params![id.to_string(), filename, now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }

    /// Whether an unfinished download already owns `filename` in `dir`, even if its file
    /// does not exist yet.
    pub fn filename_reserved(&self, dir: &Path, filename: &str) -> Result<bool, StoreError> {
        self.with_conn(|conn| {
            Ok(conn
                .query_row(
                    "SELECT 1 FROM downloads WHERE dir = ?1 AND filename = ?2
                       AND state NOT IN ('completed', 'failed', 'cancelled') LIMIT 1",
                    params![dir.to_string_lossy(), filename],
                    |_| Ok(()),
                )
                .optional()?
                .is_some())
        })
    }

    /// Records a size learned after the download started (magnet metadata, media).
    pub fn update_download_size(&self, id: Uuid, size: Option<u64>) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET size_bytes = ?2, updated_at = ?3 WHERE id = ?1",
                params![id.to_string(), size, now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }

    pub fn update_download_progress(
        &self,
        id: Uuid,
        downloaded: u64,
        updated_at: i64,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET downloaded_bytes = ?2, updated_at = ?3 WHERE id = ?1",
                params![id.to_string(), downloaded, updated_at],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }

    pub fn update_download_url(&self, id: Uuid, url: &str) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET url = ?2, updated_at = ?3 WHERE id = ?1",
                params![id.to_string(), url, now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }

    pub fn set_download_metadata(
        &self,
        id: Uuid,
        etag: Option<&str>,
        last_modified: Option<&str>,
        size_bytes: Option<u64>,
        supports_ranges: bool,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET etag = ?2, last_modified = ?3, size_bytes = ?4, supports_ranges = ?5, updated_at = ?6 WHERE id = ?1",
                params![id.to_string(), etag, last_modified, size_bytes, supports_ranges, now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }

    pub fn set_hash_result(
        &self,
        id: Uuid,
        computed: Option<&str>,
        status: &str,
    ) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE downloads SET computed_hash = ?2, hash_status = ?3, updated_at = ?4 WHERE id = ?1",
                params![id.to_string(), computed, status, now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            Ok(())
        })
    }
}
