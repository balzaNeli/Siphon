use std::fs::File;
use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;

use crate::retry::{EngineError, ErrorKind};

/// Writes chunks at arbitrary offsets on one preallocated file.
/// `create` only sets the file length via `set_len`, never zero-fills.
#[derive(Debug)]
pub struct FileWriter {
    file: File,
}

impl FileWriter {
    pub fn create(path: &Path, total_size: Option<u64>) -> Result<Self, EngineError> {
        let file = File::options()
            .create(true)
            .truncate(true)
            .write(true)
            .read(true)
            .open(path)
            .map_err(|err| map_io_error(&err))?;
        if let Some(size) = total_size {
            file.set_len(size).map_err(|err| map_io_error(&err))?;
        }
        Ok(Self { file })
    }

    /// Opens an existing partial file for resuming, without truncating it.
    pub fn resume(path: &Path, total_size: Option<u64>) -> Result<Self, EngineError> {
        let file = File::options()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|err| map_io_error(&err))?;
        if let Some(size) = total_size {
            let current = file.metadata().map_err(|err| map_io_error(&err))?.len();
            if current != size {
                file.set_len(size).map_err(|err| map_io_error(&err))?;
            }
        }
        Ok(Self { file })
    }

    pub fn write_at(&self, offset: u64, data: &[u8]) -> Result<(), EngineError> {
        #[cfg(windows)]
        let written = self.file.seek_write(data, offset);
        #[cfg(unix)]
        let written = self.file.write_at(data, offset);

        match written {
            Ok(n) if n == data.len() => Ok(()),
            Ok(n) => Err(EngineError::new(
                ErrorKind::Network,
                format!("short write at {offset}: {n}/{} bytes", data.len()),
            )),
            Err(err) => Err(map_io_error(&err)),
        }
    }

    pub fn finish(self) -> Result<(), EngineError> {
        self.file.sync_all().map_err(|err| map_io_error(&err))
    }
}

pub fn map_io_error(err: &std::io::Error) -> EngineError {
    let kind = match err.kind() {
        std::io::ErrorKind::PermissionDenied => ErrorKind::Permission,
        _ => match err.raw_os_error() {
            #[cfg(unix)]
            Some(28) => ErrorKind::DiskFull, // ENOSPC
            #[cfg(windows)]
            Some(112) => ErrorKind::DiskFull, // ERROR_DISK_FULL
            _ => ErrorKind::Network,
        },
    };
    EngineError::new(kind, err.to_string())
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Arc;

    use super::*;

    const SIZE: u64 = 512 * 1024 * 1024;

    #[test]
    fn preallocates_with_set_len_without_zero_filling() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.bin");
        let writer = FileWriter::create(&path, Some(SIZE)).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), SIZE);
        writer.write_at(SIZE - 4, b"tail").unwrap();
        writer.finish().unwrap();

        let mut file = std::fs::File::open(&path).unwrap();
        file.seek(SeekFrom::Start(SIZE - 4)).unwrap();
        let mut buf = [0u8; 4];
        file.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"tail");
    }

    #[test]
    fn concurrent_writes_land_at_their_offsets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("concurrent.bin");
        let writer = Arc::new(FileWriter::create(&path, Some(4 * 4096)).unwrap());
        let handles: Vec<_> = (0..4u8)
            .map(|i| {
                let writer = writer.clone();
                std::thread::spawn(move || writer.write_at(u64::from(i) * 4096, &[i; 4096]))
            })
            .collect();
        for handle in handles {
            handle.join().unwrap().unwrap();
        }
        Arc::try_unwrap(writer)
            .expect("unique writer")
            .finish()
            .unwrap();

        let data = std::fs::read(&path).unwrap();
        for i in 0..4usize {
            assert!(data[i * 4096..(i + 1) * 4096].iter().all(|b| *b == i as u8));
        }
    }

    #[test]
    fn maps_disk_full_and_permission_errors() {
        assert_eq!(
            map_io_error(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)).kind,
            ErrorKind::Permission
        );
        #[cfg(unix)]
        assert_eq!(
            map_io_error(&std::io::Error::from_raw_os_error(28)).kind, // ENOSPC
            ErrorKind::DiskFull
        );
        #[cfg(windows)]
        assert_eq!(
            map_io_error(&std::io::Error::from_raw_os_error(112)).kind, // ERROR_DISK_FULL
            ErrorKind::DiskFull
        );
    }
}
