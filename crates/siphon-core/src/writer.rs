use std::fs::File;
use std::path::Path;
use std::sync::Arc;

#[cfg(unix)]
use std::os::unix::fs::FileExt;
#[cfg(windows)]
use std::os::windows::fs::FileExt;

use bytes::Bytes;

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
        write_all_at(&self.file, offset, data).map_err(|err| map_io_error(&err))
    }

    /// Writes on the blocking pool so disk latency never stalls the async runtime.
    pub async fn write_at_async(
        self: &Arc<Self>,
        offset: u64,
        data: Bytes,
    ) -> Result<(), EngineError> {
        let writer = Arc::clone(self);
        tokio::task::spawn_blocking(move || writer.write_at(offset, &data))
            .await
            .map_err(|err| {
                EngineError::new(ErrorKind::Storage, format!("write task failed: {err}"))
            })?
    }

    /// Like [`write_at_async`](Self::write_at_async), but hands the allocation back to the
    /// caller so a worker reuses one buffer instead of allocating per socket read.
    pub async fn write_at_async_reuse(
        self: &Arc<Self>,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Vec<u8>, EngineError> {
        let writer = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            writer.write_at(offset, &data)?;
            Ok::<_, EngineError>(data)
        })
        .await
        .map_err(|err| EngineError::new(ErrorKind::Storage, format!("write task failed: {err}")))?
    }

    /// Truncates or extends the underlying file to `len` bytes.
    pub fn truncate(&self, len: u64) -> Result<(), EngineError> {
        self.file.set_len(len).map_err(|err| map_io_error(&err))
    }

    /// Truncates or extends the file on the blocking pool.
    pub async fn truncate_async(self: &Arc<Self>, len: u64) -> Result<(), EngineError> {
        let writer = Arc::clone(self);
        tokio::task::spawn_blocking(move || writer.truncate(len))
            .await
            .map_err(|err| {
                EngineError::new(ErrorKind::Storage, format!("truncate task failed: {err}"))
            })?
    }

    pub fn finish(self) -> Result<(), EngineError> {
        self.file.sync_all().map_err(|err| map_io_error(&err))
    }

    /// Flushes to disk through a shared handle; writes still in flight elsewhere are harmless.
    pub async fn sync_async(self: &Arc<Self>) -> Result<(), EngineError> {
        let writer = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            writer.file.sync_all().map_err(|err| map_io_error(&err))
        })
        .await
        .map_err(|err| EngineError::new(ErrorKind::Storage, format!("sync task failed: {err}")))?
    }
}

#[cfg(unix)]
fn write_all_at(file: &File, offset: u64, data: &[u8]) -> std::io::Result<()> {
    file.write_all_at(data, offset)
}

#[cfg(windows)]
fn write_all_at(file: &File, mut offset: u64, mut data: &[u8]) -> std::io::Result<()> {
    while !data.is_empty() {
        match file.seek_write(data, offset) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "failed to write whole buffer",
                ))
            }
            Ok(written) => {
                data = &data[written..];
                offset += written as u64;
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

pub fn map_io_error(err: &std::io::Error) -> EngineError {
    let kind = match err.kind() {
        std::io::ErrorKind::PermissionDenied => ErrorKind::Permission,
        std::io::ErrorKind::StorageFull => ErrorKind::DiskFull,
        _ => match err.raw_os_error() {
            #[cfg(unix)]
            Some(28) => ErrorKind::DiskFull, // ENOSPC
            #[cfg(windows)]
            Some(112) => ErrorKind::DiskFull, // ERROR_DISK_FULL
            _ => ErrorKind::Storage,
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

    #[tokio::test]
    async fn async_write_hands_the_allocation_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("reuse.bin");
        let writer = Arc::new(FileWriter::create(&path, Some(8)).unwrap());
        let mut buffer = Vec::with_capacity(8);
        buffer.extend_from_slice(b"abcd");
        let capacity = buffer.capacity();

        buffer = writer.write_at_async_reuse(0, buffer).await.unwrap();
        assert_eq!(buffer.as_slice(), b"abcd");
        assert_eq!(buffer.capacity(), capacity, "allocation must be reused");

        buffer.clear();
        buffer.extend_from_slice(b"efgh");
        let _ = writer.write_at_async_reuse(4, buffer).await.unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abcdefgh");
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

    #[test]
    fn maps_unknown_io_errors_to_non_retryable_storage() {
        let error = map_io_error(&std::io::Error::from(std::io::ErrorKind::NotFound));
        assert_eq!(error.kind, ErrorKind::Storage);
        assert!(!error.is_retryable());
    }
}
