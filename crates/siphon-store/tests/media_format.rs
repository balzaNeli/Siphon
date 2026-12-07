//! The MP3 / MP4 choice of a media capture survives restarts (migration V3).

use std::path::PathBuf;

use siphon_core::protocol::{MediaFormat, Protocol};
use siphon_core::state::DownloadState;
use siphon_store::db::Database;
use siphon_store::models::DownloadRecord;
use uuid::Uuid;

fn capture(media_format: Option<MediaFormat>) -> DownloadRecord {
    DownloadRecord {
        id: Uuid::new_v4(),
        url: "https://www.youtube.com/watch?v=abc".into(),
        final_url: None,
        dir: PathBuf::from("downloads"),
        filename: "Song.mp3".into(),
        category: "streams".into(),
        size_bytes: None,
        downloaded_bytes: 0,
        etag: None,
        last_modified: None,
        supports_ranges: false,
        connections: 0,
        state: DownloadState::Queued,
        error_kind: None,
        error_message: None,
        expected_hash: None,
        hash_algo: None,
        computed_hash: None,
        hash_status: "none".into(),
        created_at: 1,
        started_at: None,
        completed_at: None,
        updated_at: 1,
        protocol: Protocol::Media,
        media_format,
    }
}

#[test]
fn stores_the_media_format_of_a_capture() {
    let db = Database::open_in_memory().unwrap();
    for format in [Some(MediaFormat::Mp3), Some(MediaFormat::Mp4), None] {
        let record = capture(format);
        db.insert_download(&record).unwrap();
        assert_eq!(
            db.get_download(record.id).unwrap().unwrap().media_format,
            format
        );
    }
}

#[test]
fn v2_databases_gain_an_empty_media_format() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v2.db");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE downloads (
                id TEXT PRIMARY KEY NOT NULL, url TEXT NOT NULL, final_url TEXT,
                dir TEXT NOT NULL, filename TEXT NOT NULL, category TEXT NOT NULL,
                size_bytes INTEGER, downloaded_bytes INTEGER NOT NULL DEFAULT 0, etag TEXT,
                last_modified TEXT, supports_ranges INTEGER NOT NULL DEFAULT 0,
                connections INTEGER NOT NULL DEFAULT 8, state TEXT NOT NULL, error_kind TEXT,
                error_message TEXT, expected_hash TEXT, hash_algo TEXT, computed_hash TEXT,
                hash_status TEXT NOT NULL DEFAULT 'none', created_at INTEGER NOT NULL,
                started_at INTEGER, completed_at INTEGER, updated_at INTEGER NOT NULL,
                protocol TEXT NOT NULL DEFAULT 'http');
             CREATE TABLE chunks (download_id TEXT NOT NULL, idx INTEGER NOT NULL,
                start INTEGER NOT NULL, end INTEGER NOT NULL,
                downloaded INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL,
                updated_at INTEGER NOT NULL, PRIMARY KEY (download_id, idx));
             CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
             INSERT INTO downloads (id, url, dir, filename, category, state, created_at,
                                    updated_at, protocol)
             VALUES ('6b1f1d3e-0c39-4b5e-9a35-1f6f1c1f0002', 'https://v.example/w', 'd',
                     'Clip.webm', 'streams', 'paused', 1, 1, 'media');
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    let db = Database::open(&path).unwrap();
    let records = db.list_downloads().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].protocol, Protocol::Media);
    assert_eq!(records[0].media_format, None);
    assert_eq!(db.schema_version().unwrap(), 3);
}
