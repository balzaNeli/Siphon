use std::str::FromStr;

use std::path::Path;

use rusqlite::{named_params, params, Connection, OptionalExtension, Row};
use uuid::Uuid;

use siphon_core::retry::EngineError;
use siphon_core::state::{DownloadState, InvalidTransition};

use crate::db::{now_ms, Database, StoreError};
use crate::models::DownloadRecord;

const COLUMNS: &str = "id, url, final_url, dir, filename, category, size_bytes, downloaded_bytes, etag, last_modified, supports_ranges, connections, state, error_kind, error_message, expected_hash, hash_algo, computed_hash, hash_status, created_at, started_at, completed_at, updated_at";

impl Database {
    pub fn insert_download(&self, record: &DownloadRecord) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute(
                &format!(
                    "INSERT INTO downloads ({COLUMNS}) VALUES (
                        :id, :url, :final_url, :dir, :filename, :category, :size_bytes, :downloaded_bytes,
                        :etag, :last_modified, :supports_ranges, :connections, :state, :error_kind, :error_message,
                        :expected_hash, :hash_algo, :computed_hash, :hash_status, :created_at, :started_at,
                        :completed_at, :updated_at)"
                ),
                named_params! {
                    ":id": record.id.to_string(),
                    ":url": record.url,
                    ":final_url": record.final_url,
                    ":dir": record.dir.to_string_lossy(),
                    ":filename": record.filename,
                    ":category": record.category,
                    ":size_bytes": record.size_bytes,
                    ":downloaded_bytes": record.downloaded_bytes,
                    ":etag": record.etag,
                    ":last_modified": record.last_modified,
                    ":supports_ranges": record.supports_ranges,
                    ":connections": record.connections,
                    ":state": record.state.as_str(),
                    ":error_kind": record.error_kind,
                    ":error_message": record.error_message,
                    ":expected_hash": record.expected_hash,
                    ":hash_algo": record.hash_algo,
                    ":computed_hash": record.computed_hash,
                    ":hash_status": record.hash_status,
                    ":created_at": record.created_at,
                    ":started_at": record.started_at,
                    ":completed_at": record.completed_at,
                    ":updated_at": record.updated_at,
                },
            )?;
            Ok(())
        })
    }

    pub fn get_download(&self, id: Uuid) -> Result<Option<DownloadRecord>, StoreError> {
        self.with_conn(|conn| {
            Ok(conn
                .query_row(
                    &format!("SELECT {COLUMNS} FROM downloads WHERE id = ?1"),
                    [id.to_string()],
                    map_download,
                )
                .optional()?)
        })
    }

    pub fn list_downloads(&self) -> Result<Vec<DownloadRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(&format!(
                "SELECT {COLUMNS} FROM downloads ORDER BY created_at DESC"
            ))?;
            let rows = stmt.query_map([], map_download)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
    }

    /// Writes a state without lifecycle checks (recovery and tests).
    pub fn update_download_state(
        &self,
        id: Uuid,
        state: DownloadState,
        error: Option<&EngineError>,
    ) -> Result<(), StoreError> {
        let (kind, message) = error_columns(error);
        self.with_conn(|conn| write_state(conn, id, state, kind, message))
    }

    /// Moves a download to `next` only if the lifecycle allows it, checked and written under
    /// one lock so concurrent commands cannot interleave. Returns the previous state.
    pub fn transition_download_state(
        &self,
        id: Uuid,
        next: DownloadState,
        error: Option<&EngineError>,
    ) -> Result<DownloadState, StoreError> {
        let (kind, message) = error_columns(error);
        self.with_conn(|conn| {
            let current: Option<String> = conn
                .query_row(
                    "SELECT state FROM downloads WHERE id = ?1",
                    [id.to_string()],
                    |row| row.get(0),
                )
                .optional()?;
            let current = current.ok_or(StoreError::NotFound)?;
            let current = DownloadState::from_str(&current)
                .map_err(|error| StoreError::Invalid(error.to_string()))?;
            if current != next && !current.can_transition_to(next) {
                return Err(InvalidTransition {
                    from: current,
                    to: next,
                }
                .into());
            }
            write_state(conn, id, next, kind, message)?;
            Ok(current)
        })
    }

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
                       AND state NOT IN ('completed', 'cancelled') LIMIT 1",
                    params![dir.to_string_lossy(), filename],
                    |_| Ok(()),
                )
                .optional()?
                .is_some())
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

    /// Clears progress and chunks so the download can start over from zero.
    pub fn reset_download(&self, id: Uuid) -> Result<(), StoreError> {
        self.with_conn_mut(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "DELETE FROM chunks WHERE download_id = ?1",
                [id.to_string()],
            )?;
            let changed = tx.execute(
                "UPDATE downloads SET downloaded_bytes = 0, state = 'queued',
                    error_kind = NULL, error_message = NULL, hash_status = 'none',
                    computed_hash = NULL, completed_at = NULL, updated_at = ?2
                 WHERE id = ?1",
                params![id.to_string(), now_ms()],
            )?;
            if changed == 0 {
                return Err(StoreError::NotFound);
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn delete_download(&self, id: Uuid) -> Result<(), StoreError> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM downloads WHERE id = ?1", [id.to_string()])?;
            Ok(())
        })
    }
}

fn error_columns(error: Option<&EngineError>) -> (Option<String>, Option<String>) {
    match error {
        Some(error) => (
            Some(format!("{:?}", error.kind)),
            Some(error.message.clone()),
        ),
        None => (None, None),
    }
}

fn write_state(
    conn: &Connection,
    id: Uuid,
    state: DownloadState,
    kind: Option<String>,
    message: Option<String>,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE downloads SET state = ?2, error_kind = ?3, error_message = ?4,
            completed_at = CASE WHEN ?2 IN ('completed', 'failed', 'cancelled') THEN ?5 ELSE NULL END,
            updated_at = ?5
         WHERE id = ?1",
        params![id.to_string(), state.as_str(), kind, message, now_ms()],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound);
    }
    Ok(())
}

fn map_download(row: &Row<'_>) -> rusqlite::Result<DownloadRecord> {
    let id: String = row.get("id")?;
    let id = Uuid::parse_str(&id).map_err(conversion_error)?;
    let state: String = row.get("state")?;
    let state = DownloadState::from_str(&state).map_err(conversion_error)?;
    Ok(DownloadRecord {
        id,
        url: row.get("url")?,
        final_url: row.get("final_url")?,
        dir: row.get::<_, String>("dir")?.into(),
        filename: row.get("filename")?,
        category: row.get("category")?,
        size_bytes: row.get("size_bytes")?,
        downloaded_bytes: row.get("downloaded_bytes")?,
        etag: row.get("etag")?,
        last_modified: row.get("last_modified")?,
        supports_ranges: row.get("supports_ranges")?,
        connections: row.get("connections")?,
        state,
        error_kind: row.get("error_kind")?,
        error_message: row.get("error_message")?,
        expected_hash: row.get("expected_hash")?,
        hash_algo: row.get("hash_algo")?,
        computed_hash: row.get("computed_hash")?,
        hash_status: row.get("hash_status")?,
        created_at: row.get("created_at")?,
        started_at: row.get("started_at")?,
        completed_at: row.get("completed_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn conversion_error(error: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
}
