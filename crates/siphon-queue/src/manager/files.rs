//! Where a download lives on disk: it is written to `<name>.part` and renamed when done,
//! so an unfinished file never carries the final name.

use std::path::{Path, PathBuf};

use siphon_core::filename::unique_filename_with;
use siphon_store::db::{Database, StoreError};
use siphon_store::models::DownloadRecord;

const PART_SUFFIX: &str = ".part";

pub(crate) fn part_name(filename: &str) -> String {
    format!("{filename}{PART_SUFFIX}")
}

pub(crate) fn part_path(dir: &Path, filename: &str) -> PathBuf {
    dir.join(part_name(filename))
}

/// Picks a name not used by a file, a partial file or another unfinished download in `dir`.
pub(crate) fn reserve_name(db: &Database, dir: &Path, wanted: &str) -> Result<String, StoreError> {
    let mut failure = None;
    let name = unique_filename_with(wanted, |candidate| {
        if dir.join(candidate).exists() || part_path(dir, candidate).exists() {
            return false;
        }
        match db.filename_reserved(dir, candidate) {
            Ok(reserved) => !reserved,
            Err(error) => {
                failure.get_or_insert(error);
                true
            }
        }
    });
    match failure {
        Some(error) => Err(error),
        None => Ok(name),
    }
}

/// Downloads saved before partial files existed were written under the final name.
/// Moves such a file to `.part` so it can be resumed; only a file of exactly the
/// preallocated size qualifies, so an unrelated file with the same name is left alone.
pub(crate) fn adopt_legacy_partial(record: &DownloadRecord) -> std::io::Result<()> {
    let part = part_path(&record.dir, &record.filename);
    let legacy = record.dir.join(&record.filename);
    if part.exists() || !legacy.exists() {
        return Ok(());
    }
    let Some(size) = record.size_bytes else {
        return Ok(());
    };
    if std::fs::metadata(&legacy)?.len() == size {
        std::fs::rename(&legacy, &part)?;
    }
    Ok(())
}

/// Renames the finished `.part` to its final name, choosing another free name if the
/// original was taken meanwhile. Returns the final name.
pub(crate) fn finalize(db: &Database, record: &DownloadRecord) -> std::io::Result<String> {
    let part = part_path(&record.dir, &record.filename);
    if !part.exists() {
        // Nothing to rename: finished by an older version under its final name.
        return Ok(record.filename.clone());
    }
    let name = unique_filename_with(&record.filename, |candidate| {
        let reserved_by_other = candidate != record.filename
            && db.filename_reserved(&record.dir, candidate).unwrap_or(true);
        !record.dir.join(candidate).exists() && !reserved_by_other
    });
    std::fs::rename(&part, record.dir.join(&name))?;
    Ok(name)
}

/// Deletes the partial file; a missing file is not an error.
pub(crate) fn discard_partial(dir: &Path, filename: &str) -> std::io::Result<()> {
    remove_if_exists(&part_path(dir, filename))
}

pub(crate) fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn categorize(filename: &str) -> &'static str {
    let extension = Path::new(filename)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" => "archives",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "mp3" | "wav" | "flac" | "m4a" => "media",
        "exe" | "msi" | "dmg" | "appimage" | "deb" | "rpm" | "apk" => "software",
        "pdf" | "docx" | "txt" | "md" | "csv" | "json" | "xml" => "documents",
        _ => "other",
    }
}
