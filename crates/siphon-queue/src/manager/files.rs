//! Where a download lives on disk: it is written to `<name>.part` and renamed when done,
//! so an unfinished file never carries the final name. Torrents and media captures write
//! a working folder `<name>.part/` instead; see [`finalize`].

use std::path::{Path, PathBuf};

use siphon_core::filename::unique_filename_with;
use siphon_core::protocol::Protocol;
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

/// Gives the finished download its final name, choosing another free name if the wanted
/// one was taken meanwhile. A `.part` file is renamed. A working folder holding a single
/// file gives up that file (a one-file torrent or a media capture ends as `movie.mkv`, not
/// as a folder); any other working folder becomes the download's folder. Returns the name.
pub(crate) fn finalize(db: &Database, record: &DownloadRecord) -> std::io::Result<String> {
    let part = part_path(&record.dir, &record.filename);
    if !part.exists() {
        // Nothing to rename: finished by an older version under its final name.
        return Ok(record.filename.clone());
    }
    if part.is_dir() {
        if let Some(only) = single_file(&part)? {
            let wanted = only
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| record.filename.clone());
            let name = free_name(db, record, &wanted);
            std::fs::rename(&only, record.dir.join(&name))?;
            std::fs::remove_dir(&part)?;
            return Ok(name);
        }
    }
    let name = free_name(db, record, &record.filename);
    std::fs::rename(&part, record.dir.join(&name))?;
    Ok(name)
}

/// The only entry of `folder`, when it is a regular file.
fn single_file(folder: &Path) -> std::io::Result<Option<PathBuf>> {
    let mut entries = std::fs::read_dir(folder)?;
    let (Some(first), None) = (entries.next().transpose()?, entries.next()) else {
        return Ok(None);
    };
    Ok(first.file_type()?.is_file().then(|| first.path()))
}

fn free_name(db: &Database, record: &DownloadRecord, wanted: &str) -> String {
    unique_filename_with(wanted, |candidate| {
        let reserved_by_other = candidate != record.filename
            && db.filename_reserved(&record.dir, candidate).unwrap_or(true);
        !record.dir.join(candidate).exists() && !reserved_by_other
    })
}

/// Deletes the partial file or working folder; a missing one is not an error.
pub(crate) fn discard_partial(dir: &Path, filename: &str) -> std::io::Result<()> {
    remove_if_exists(&part_path(dir, filename))
}

/// Deletes a file or a whole folder; a missing one is not an error.
pub(crate) fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    let result = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) => Err(error),
    };
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn categorize(protocol: Protocol, filename: &str) -> &'static str {
    match protocol {
        Protocol::Torrent => "torrents",
        Protocol::Media => "streams",
        Protocol::Http => categorize_by_extension(filename),
    }
}

fn categorize_by_extension(filename: &str) -> &'static str {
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
