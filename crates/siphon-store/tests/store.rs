use std::path::PathBuf;

use siphon_core::protocol::Protocol;
use siphon_core::state::DownloadState;
use siphon_store::db::Database;
use siphon_store::models::{ChunkRecord, ChunkStatus, DownloadRecord, Settings, SettingsPatch};
use uuid::Uuid;

fn sample_download() -> DownloadRecord {
    DownloadRecord {
        id: Uuid::new_v4(),
        url: "https://example.com/file.zip".into(),
        final_url: None,
        dir: PathBuf::from("downloads"),
        filename: "file.zip".into(),
        category: "archives".into(),
        size_bytes: Some(1024),
        downloaded_bytes: 0,
        etag: None,
        last_modified: None,
        supports_ranges: true,
        connections: 8,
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
        protocol: Protocol::Http,
        media_format: None,
    }
}

fn chunk(index: u32) -> ChunkRecord {
    ChunkRecord {
        index,
        start: u64::from(index) * 100,
        end: u64::from(index + 1) * 100,
        downloaded: 0,
        status: ChunkStatus::Pending,
    }
}

#[test]
fn migrates_idempotently_and_sets_user_version() {
    let db = Database::open_in_memory().unwrap();
    db.migrate().unwrap();
    db.migrate().unwrap();
    assert_eq!(db.schema_version().unwrap(), 3);
}

#[test]
fn download_roundtrip_and_chunk_cascade() {
    let db = Database::open_in_memory().unwrap();
    let record = sample_download();
    db.insert_download(&record).unwrap();
    assert_eq!(db.get_download(record.id).unwrap(), Some(record.clone()));

    db.update_download_state(record.id, DownloadState::Downloading, None)
        .unwrap();
    db.update_download_progress(record.id, 512, 2).unwrap();
    let updated = db.get_download(record.id).unwrap().unwrap();
    assert_eq!(updated.state, DownloadState::Downloading);
    assert_eq!(updated.downloaded_bytes, 512);

    db.replace_chunks(record.id, &[chunk(0), chunk(1), chunk(2)])
        .unwrap();
    assert_eq!(db.list_chunks(record.id).unwrap().len(), 3);

    db.delete_download(record.id).unwrap();
    assert!(db.list_chunks(record.id).unwrap().is_empty());
    assert!(db.get_download(record.id).unwrap().is_none());
}

#[test]
fn reset_download_clears_progress_and_chunks() {
    let db = Database::open_in_memory().unwrap();
    let record = sample_download();
    db.insert_download(&record).unwrap();
    db.update_download_state(record.id, DownloadState::Failed, None)
        .unwrap();
    db.update_download_progress(record.id, 900, 2).unwrap();
    db.replace_chunks(record.id, &[chunk(0), chunk(1)]).unwrap();

    db.reset_download(record.id).unwrap();

    let record = db.get_download(record.id).unwrap().unwrap();
    assert_eq!(record.state, DownloadState::Queued);
    assert_eq!(record.downloaded_bytes, 0);
    assert!(db.list_chunks(record.id).unwrap().is_empty());
}

#[test]
fn settings_have_defaults_and_persist() {
    let db = Database::open_in_memory().unwrap();
    let mut settings: Settings = db.get_settings().unwrap();
    assert_eq!(settings.max_active_downloads, 3);
    assert_eq!(settings.connections_per_download, 8);
    settings.global_speed_limit = Some(1_000_000);
    db.save_settings(&settings).unwrap();
    assert_eq!(
        db.get_settings().unwrap().global_speed_limit,
        Some(1_000_000)
    );
}

#[test]
fn null_speed_limit_in_a_patch_removes_the_limit() {
    let mut settings = Settings {
        global_speed_limit: Some(1_000_000),
        ..Settings::default()
    };
    let keep: siphon_store::models::SettingsPatch =
        serde_json::from_str(r#"{"maxActiveDownloads": 4}"#).unwrap();
    settings.apply(&keep);
    assert_eq!(settings.global_speed_limit, Some(1_000_000));

    let clear: siphon_store::models::SettingsPatch =
        serde_json::from_str(r#"{"globalSpeedLimit": null}"#).unwrap();
    settings.apply(&clear);
    assert_eq!(settings.global_speed_limit, None);
}

#[test]
fn settings_validation_rejects_values_that_stall_the_queue() {
    let invalid = Settings {
        max_active_downloads: 0,
        ..Settings::default()
    };
    assert!(invalid.validate().is_err());
    assert!(Settings {
        connections_per_download: 0,
        ..Settings::default()
    }
    .validate()
    .is_err());
    assert!(Settings::default().validate().is_ok());
    assert_eq!(invalid.normalized().max_active_downloads, 1);
}

#[test]
fn transitions_follow_the_lifecycle() {
    let db = Database::open_in_memory().unwrap();
    let record = sample_download();
    db.insert_download(&record).unwrap();
    db.update_download_state(record.id, DownloadState::Completed, None)
        .unwrap();
    assert!(db
        .transition_download_state(record.id, DownloadState::Queued, None)
        .is_err());
    assert_eq!(
        db.get_download(record.id).unwrap().unwrap().state,
        DownloadState::Completed
    );
}

#[test]
fn reserves_names_of_unfinished_downloads() {
    let db = Database::open_in_memory().unwrap();
    let record = sample_download();
    db.insert_download(&record).unwrap();
    assert!(db.filename_reserved(&record.dir, "file.zip").unwrap());
    assert!(!db.filename_reserved(&record.dir, "other.zip").unwrap());
    db.update_download_state(record.id, DownloadState::Completed, None)
        .unwrap();
    assert!(!db.filename_reserved(&record.dir, "file.zip").unwrap());
}

#[test]
fn v1_databases_keep_their_downloads_as_http() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.db");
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
                started_at INTEGER, completed_at INTEGER, updated_at INTEGER NOT NULL);
             CREATE TABLE chunks (download_id TEXT NOT NULL, idx INTEGER NOT NULL,
                start INTEGER NOT NULL, end INTEGER NOT NULL,
                downloaded INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL,
                updated_at INTEGER NOT NULL, PRIMARY KEY (download_id, idx));
             CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
             INSERT INTO downloads (id, url, dir, filename, category, state, created_at, updated_at)
             VALUES ('6b1f1d3e-0c39-4b5e-9a35-1f6f1c1f0001', 'https://e.com/a.zip', 'd', 'a.zip',
                     'archives', 'paused', 1, 1);
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }
    let db = Database::open(&path).unwrap();
    let records = db.list_downloads().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].protocol, Protocol::Http);
    assert_eq!(db.schema_version().unwrap(), 3);
}

#[test]
fn stores_the_protocol_of_each_download() {
    let db = Database::open_in_memory().unwrap();
    let record = DownloadRecord {
        protocol: Protocol::Torrent,
        url: "magnet:?xt=urn:btih:abc".into(),
        ..sample_download()
    };
    db.insert_download(&record).unwrap();
    assert_eq!(
        db.get_download(record.id).unwrap().unwrap().protocol,
        Protocol::Torrent
    );
}

#[test]
fn media_tool_paths_can_be_set_and_cleared() {
    let db = Database::open_in_memory().unwrap();
    let mut settings = db.get_settings().unwrap();
    assert_eq!(settings.yt_dlp_path, None);

    let patch: SettingsPatch =
        serde_json::from_str(r#"{"ytDlpPath": "/opt/yt-dlp", "ffmpegPath": "  "}"#).unwrap();
    settings.apply(&patch);
    assert_eq!(settings.yt_dlp_path, Some(PathBuf::from("/opt/yt-dlp")));
    assert_eq!(
        settings.ffmpeg_path, None,
        "blank paths mean: search the PATH"
    );
    db.save_settings(&settings).unwrap();
    assert_eq!(db.get_settings().unwrap(), settings);

    let clear: SettingsPatch = serde_json::from_str(r#"{"ytDlpPath": null}"#).unwrap();
    settings.apply(&clear);
    assert_eq!(settings.yt_dlp_path, None);
}
