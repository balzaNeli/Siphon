//! Helpers shared by the single-stream and multi-connection download paths.

use std::sync::Arc;
use std::time::Duration;

use reqwest::header::CONTENT_RANGE;
use tokio::sync::watch;

use crate::engine::{DownloadControl, EngineEvent, ProgressListener};
use crate::http::probe::probe;
use crate::retry::{Backoff, EngineError, ErrorKind};
use crate::state::DownloadState;
use crate::types::Probe;
use crate::writer::FileWriter;

pub(crate) const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
pub(crate) const CHUNK_SNAPSHOT_INTERVAL: Duration = Duration::from_secs(1);
pub(crate) const IDLE_RETRY: Duration = Duration::from_millis(100);
pub(crate) const MAX_RETRIES: u32 = 10;
pub(crate) const BACKOFF_BASE: Duration = Duration::from_millis(500);
pub(crate) const BACKOFF_CAP: Duration = Duration::from_secs(60);

/// Bytes coalesced per connection before one positional write. Network reads arrive
/// in much smaller pieces, so this cuts `pwrite` syscalls by an order of magnitude
/// while staying well under the 256 KiB-per-connection budget.
pub(crate) const IO_BUFFER_SIZE: usize = 128 * 1024;

/// How often a worker refreshes the scheduler's speed estimate. The byte counters
/// are atomic and updated on every flush; only the EWMA sample needs the lock.
pub(crate) const SPEED_REPORT_INTERVAL: Duration = Duration::from_millis(100);

/// Writes `buffer` at `*offset`, advances the offset and gives the allocation back
/// to the buffer so the next read reuses it instead of allocating again.
pub(crate) async fn flush_buffer(
    writer: &Arc<FileWriter>,
    offset: &mut u64,
    buffer: &mut Vec<u8>,
) -> Result<(), EngineError> {
    if buffer.is_empty() {
        return Ok(());
    }
    let data = std::mem::take(buffer);
    let data = writer.write_at_async_reuse(*offset, data).await?;
    *offset += data.len() as u64;
    *buffer = data;
    buffer.clear();
    Ok(())
}

pub(crate) fn network_error(error: reqwest::Error) -> EngineError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    EngineError::new(kind, error.to_string())
}

/// Sleeps with jittered exponential backoff, failing once the retry budget is spent.
pub(crate) async fn retry_delay(
    retries: &mut u32,
    backoff: &mut Backoff,
) -> Result<(), EngineError> {
    if *retries >= MAX_RETRIES {
        return Err(EngineError::new(ErrorKind::Network, "retry limit reached"));
    }
    *retries += 1;
    tokio::time::sleep(backoff.next_delay(fastrand::f64())).await;
    Ok(())
}

/// Picks the `If-Range` validator. Weak ETags are not allowed there (RFC 9110 §13.1.5),
/// so they fall back to `Last-Modified`.
pub(crate) fn if_range_validator(
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Option<String> {
    etag.filter(|tag| !tag.starts_with("W/"))
        .or(last_modified)
        .map(str::to_string)
}

/// `Content-Range: bytes <start>-<end>/<total>` as `(start, end_inclusive, total)`.
pub(crate) fn parse_content_range(response: &reqwest::Response) -> Option<(u64, u64, Option<u64>)> {
    let value = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let spec = value.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = spec.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    Some((
        start.trim().parse().ok()?,
        end.trim().parse().ok()?,
        total.trim().parse().ok(),
    ))
}

/// Rejects a 206 that does not start where it was asked to, or that describes another size:
/// writing it would put bytes at the wrong offset.
pub(crate) fn check_partial(
    response: &reqwest::Response,
    expected_start: u64,
    expected_total: Option<u64>,
) -> Result<(), EngineError> {
    let Some((start, _end, total)) = parse_content_range(response) else {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "partial response without a valid Content-Range",
        ));
    };
    if start != expected_start {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            format!("server answered range from {start}, expected {expected_start}"),
        ));
    }
    if let (Some(expected), Some(total)) = (expected_total, total) {
        if expected != total {
            return Err(EngineError::new(
                ErrorKind::ResourceChanged,
                "resource size changed",
            ));
        }
    }
    Ok(())
}

pub(crate) fn is_stop(action: &Option<DownloadControl>) -> bool {
    matches!(
        action,
        Some(DownloadControl::Pause | DownloadControl::Cancel)
    )
}

pub(crate) fn is_cancel(control: &watch::Receiver<Option<DownloadControl>>) -> bool {
    matches!(*control.borrow(), Some(DownloadControl::Cancel))
}

/// Waits until the user supplies a working URL (validated against the original resource)
/// or stops the download. `Ok(None)` means pause or cancel.
pub(crate) async fn await_new_url(
    client: &reqwest::Client,
    control: &mut watch::Receiver<Option<DownloadControl>>,
    total: Option<u64>,
    expected_etag: Option<&str>,
    listener: &ProgressListener,
) -> Result<Option<Probe>, EngineError> {
    loop {
        // A command sent before we started waiting is still unseen, so act on it first.
        if !control.has_changed().unwrap_or(false) && control.changed().await.is_err() {
            return Ok(None);
        }
        let action = control.borrow_and_update().clone();
        match action {
            Some(DownloadControl::UpdateUrl(url)) => {
                let probed = probe(client, &url).await?;
                if let Some(total) = total {
                    if probed.total_bytes != Some(total) {
                        return Err(EngineError::new(
                            ErrorKind::ResourceChanged,
                            "resource size changed",
                        ));
                    }
                }
                if !validators_compatible(expected_etag, probed.etag.as_deref()) {
                    return Err(EngineError::new(
                        ErrorKind::ResourceChanged,
                        "resource changed at the new url",
                    ));
                }
                listener(EngineEvent::State(DownloadState::Downloading));
                return Ok(Some(probed));
            }
            Some(DownloadControl::Pause | DownloadControl::Cancel) => return Ok(None),
            None => {}
        }
    }
}

pub(crate) fn validators_compatible(old: Option<&str>, new: Option<&str>) -> bool {
    match (old, new) {
        (Some(old), Some(new)) => old.trim_start_matches("W/") == new.trim_start_matches("W/"),
        _ => true,
    }
}

pub(crate) fn is_auth_status(status: u16) -> bool {
    matches!(status, 401 | 403 | 410)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators_must_match_when_both_exist() {
        assert!(validators_compatible(Some("\"v1\""), Some("\"v1\"")));
        assert!(!validators_compatible(Some("\"v1\""), Some("\"v2\"")));
        assert!(validators_compatible(None, Some("\"v2\"")));
        assert!(validators_compatible(Some("\"v1\""), None));
        assert!(validators_compatible(Some("W/\"v1\""), Some("\"v1\"")));
    }

    #[test]
    fn weak_etags_are_not_used_for_if_range() {
        assert_eq!(
            if_range_validator(Some("W/\"v1\""), Some("Tue, 01 Jan 2030 00:00:00 GMT")).as_deref(),
            Some("Tue, 01 Jan 2030 00:00:00 GMT")
        );
        assert_eq!(if_range_validator(Some("W/\"v1\""), None), None);
        assert_eq!(
            if_range_validator(Some("\"v1\""), Some("x")).as_deref(),
            Some("\"v1\"")
        );
    }
}
