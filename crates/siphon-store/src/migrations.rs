use rusqlite::Connection;

use crate::db::StoreError;

pub fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(V1)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }
    if version < 2 {
        let tx = conn.transaction()?;
        tx.execute_batch(V2)?;
        tx.pragma_update(None, "user_version", 2)?;
        tx.commit()?;
    }
    if version < 3 {
        let tx = conn.transaction()?;
        tx.execute_batch(V3)?;
        tx.pragma_update(None, "user_version", 3)?;
        tx.commit()?;
    }
    Ok(())
}

/// MP3 / MP4 choice of a media capture, kept so a resume produces the same file.
const V3: &str = r#"
ALTER TABLE downloads ADD COLUMN media_format TEXT;
"#;

/// v0.2: torrents and media captures share the queue with HTTP downloads.
const V2: &str = r#"
ALTER TABLE downloads ADD COLUMN protocol TEXT NOT NULL DEFAULT 'http';
"#;

const V1: &str = r#"
CREATE TABLE downloads (
    id                TEXT PRIMARY KEY NOT NULL,
    url               TEXT NOT NULL,
    final_url         TEXT,
    dir               TEXT NOT NULL,
    filename          TEXT NOT NULL,
    category          TEXT NOT NULL,
    size_bytes        INTEGER,
    downloaded_bytes  INTEGER NOT NULL DEFAULT 0,
    etag              TEXT,
    last_modified     TEXT,
    supports_ranges   INTEGER NOT NULL DEFAULT 0,
    connections       INTEGER NOT NULL DEFAULT 8,
    state             TEXT NOT NULL,
    error_kind        TEXT,
    error_message     TEXT,
    expected_hash     TEXT,
    hash_algo         TEXT,
    computed_hash     TEXT,
    hash_status       TEXT NOT NULL DEFAULT 'none',
    created_at        INTEGER NOT NULL,
    started_at        INTEGER,
    completed_at      INTEGER,
    updated_at        INTEGER NOT NULL
);

CREATE TABLE chunks (
    download_id  TEXT NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
    idx          INTEGER NOT NULL,
    start        INTEGER NOT NULL,
    end          INTEGER NOT NULL,
    downloaded   INTEGER NOT NULL DEFAULT 0,
    status       TEXT NOT NULL,
    updated_at   INTEGER NOT NULL,
    PRIMARY KEY (download_id, idx)
);

CREATE TABLE settings (
    key    TEXT PRIMARY KEY NOT NULL,
    value  TEXT NOT NULL
);

CREATE INDEX idx_downloads_state ON downloads(state);
CREATE INDEX idx_downloads_created_at ON downloads(created_at);
CREATE INDEX idx_chunks_download_status ON chunks(download_id, status);
"#;
