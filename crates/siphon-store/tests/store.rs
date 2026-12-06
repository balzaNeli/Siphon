use std::path::PathBuf;

use siphon_core::state::DownloadState;
use siphon_store::db::Database;
use siphon_store::models::{ChunkRecord, ChunkStatus, DownloadRecord, Settings};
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
    assert_eq!(db.schema_version().unwrap(), 1);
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
