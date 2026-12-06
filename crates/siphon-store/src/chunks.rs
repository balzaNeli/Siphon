use std::str::FromStr;

use rusqlite::{params, Row};
use uuid::Uuid;

use crate::db::{now_ms, Database, StoreError};
use crate::models::{ChunkRecord, ChunkStatus};

impl Database {
    pub fn replace_chunks(&self, id: Uuid, chunks: &[ChunkRecord]) -> Result<(), StoreError> {
        self.with_conn_mut(|conn| {
            let tx = conn.transaction()?;
            tx.execute(
                "DELETE FROM chunks WHERE download_id = ?1",
                [id.to_string()],
            )?;
            {
                let mut stmt = tx.prepare(
                    "INSERT INTO chunks (download_id, idx, start, end, downloaded, status, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?;
                for chunk in chunks {
                    stmt.execute(params![
                        id.to_string(),
                        chunk.index,
                        chunk.start,
                        chunk.end,
                        chunk.downloaded,
                        chunk.status.as_str(),
                        now_ms(),
                    ])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn list_chunks(&self, id: Uuid) -> Result<Vec<ChunkRecord>, StoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT idx, start, end, downloaded, status FROM chunks WHERE download_id = ?1 ORDER BY idx",
            )?;
            let rows = stmt.query_map([id.to_string()], map_chunk)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
    }
}

fn map_chunk(row: &Row<'_>) -> rusqlite::Result<ChunkRecord> {
    let status: String = row.get("status")?;
    let status = ChunkStatus::from_str(&status).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            4,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, error)),
        )
    })?;
    Ok(ChunkRecord {
        index: row.get("idx")?,
        start: row.get("start")?,
        end: row.get("end")?,
        downloaded: row.get("downloaded")?,
        status,
    })
}
