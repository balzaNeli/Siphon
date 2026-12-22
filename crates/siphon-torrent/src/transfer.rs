//! One torrent in the session: added, watched until it finishes or is stopped, then
//! taken out of the session (its files stay; the queue decides what to delete).

use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ManagedTorrent, Session, TorrentStats,
};
use siphon_core::engine::{DownloadControl, DownloadOutcome, EngineEvent, ProgressListener};
use siphon_core::limiter::SpeedLimiter;
use siphon_core::retry::{EngineError, ErrorKind};
use siphon_core::state::DownloadState;
use siphon_core::types::EngineStats;
use tokio::sync::watch;

use crate::source::Loaded;

pub(crate) struct Transfer {
    pub session: Arc<Session>,
    pub loaded: Loaded,
    pub folder: PathBuf,
    pub peers: Vec<SocketAddr>,
    pub poll_interval: Duration,
    pub limiter: Option<Arc<SpeedLimiter>>,
}

pub(crate) async fn run(
    transfer: Transfer,
    listener: ProgressListener,
    mut control: watch::Receiver<Option<DownloadControl>>,
) -> Result<DownloadOutcome, EngineError> {
    let Transfer {
        session,
        loaded,
        folder,
        peers,
        poll_interval,
        limiter,
    } = transfer;
    let add = match loaded {
        Loaded::Magnet(magnet) => AddTorrent::from_url(magnet),
        Loaded::Metainfo(bytes) => AddTorrent::from_bytes(bytes),
    };
    let options = AddTorrentOptions {
        output_folder: Some(folder.to_string_lossy().into_owned()),
        // Required by librqbit 9.1 (session.rs:260-266) to reopen existing files on
        // resume/seed; it does not truncate downloaded pieces.
        overwrite: true,
        initial_peers: (!peers.is_empty()).then_some(peers),
        ..Default::default()
    };

    // A magnet only becomes a torrent once a peer sends its metadata, which can take a
    // while: a pause or cancel meanwhile simply abandons the lookup.
    let added = tokio::select! {
        added = session.add_torrent(add, Some(options)) => added,
        stop = stopped(&mut control) => return Ok(outcome(stop, 0)),
    };
    let handle = match added {
        Ok(AddTorrentResponse::Added(_, handle)) => handle,
        Ok(AddTorrentResponse::AlreadyManaged(..)) => {
            return Err(EngineError::new(
                ErrorKind::Unsupported,
                "este torrent já está sendo baixado por outro item da fila",
            ))
        }
        Ok(AddTorrentResponse::ListOnly(_)) => {
            return Err(EngineError::new(
                ErrorKind::Unsupported,
                "torrent sem conteúdo",
            ))
        }
        Err(error) => {
            return Err(EngineError::new(
                ErrorKind::Network,
                format!("não foi possível abrir o torrent: {error:#}"),
            ))
        }
    };
    listener(EngineEvent::State(DownloadState::Downloading));

    let mut ticker = tokio::time::interval(poll_interval);
    let mut reported_total = None;
    let mut applied_limit = None;
    let result = loop {
        tokio::select! {
            _ = ticker.tick() => {}
            stop = stopped(&mut control) => {
                break Ok(outcome(stop, handle.stats().progress_bytes));
            }
        }
        sync_limit(&session, limiter.as_deref(), &mut applied_limit);
        let stats = handle.stats();
        report(&listener, &stats, &mut reported_total);
        if let Some(error) = &stats.error {
            break Err(classify(error));
        }
        if stats.finished {
            break Ok(outcome(DownloadState::Completed, stats.total_bytes));
        }
    };
    forget(&session, &handle).await;
    result
}

/// Waits for a pause or cancel; a new url means nothing to a torrent.
async fn stopped(control: &mut watch::Receiver<Option<DownloadControl>>) -> DownloadState {
    loop {
        if control.changed().await.is_err() {
            // The queue dropped the handle: treat it as a pause, keeping the files.
            return DownloadState::Paused;
        }
        match *control.borrow_and_update() {
            Some(DownloadControl::Pause) => return DownloadState::Paused,
            Some(DownloadControl::Cancel) => return DownloadState::Cancelled,
            Some(DownloadControl::UpdateUrl(_)) | None => {}
        }
    }
}

fn outcome(state: DownloadState, downloaded_bytes: u64) -> DownloadOutcome {
    DownloadOutcome {
        downloaded_bytes,
        state,
        resume: None,
        stats: EngineStats::default(),
    }
}

fn report(listener: &ProgressListener, stats: &TorrentStats, reported_total: &mut Option<u64>) {
    if stats.total_bytes > 0 && *reported_total != Some(stats.total_bytes) {
        *reported_total = Some(stats.total_bytes);
        listener(EngineEvent::Metadata {
            total_bytes: Some(stats.total_bytes),
        });
    }
    let peers = stats
        .live
        .as_ref()
        .map(|live| live.snapshot.peer_stats.live)
        .unwrap_or(0);
    listener(EngineEvent::Progress {
        downloaded_bytes: stats.progress_bytes,
        active_connections: u16::try_from(peers).unwrap_or(u16::MAX),
    });
    listener(EngineEvent::Uploaded {
        uploaded_bytes: stats.uploaded_bytes,
    });
}

/// Mirrors the global speed limit onto the session whenever it changes.
fn sync_limit(
    session: &Session,
    limiter: Option<&SpeedLimiter>,
    applied: &mut Option<Option<u64>>,
) {
    let Some(limiter) = limiter else {
        return;
    };
    let limit = limiter.limit();
    if *applied == Some(limit) {
        return;
    }
    *applied = Some(limit);
    let bps = limit.and_then(|limit| NonZeroU32::new(u32::try_from(limit).unwrap_or(u32::MAX)));
    session.ratelimits.set_download_bps(bps);
}

fn classify(error: &str) -> EngineError {
    let lower = error.to_ascii_lowercase();
    let kind = if lower.contains("no space") || lower.contains("disk full") {
        ErrorKind::DiskFull
    } else if lower.contains("permission denied") || lower.contains("access is denied") {
        ErrorKind::Permission
    } else {
        ErrorKind::Storage
    };
    EngineError::new(kind, format!("erro no torrent: {error}"))
}

/// Takes the torrent out of the session, keeping its files.
async fn forget(session: &Session, handle: &Arc<ManagedTorrent>) {
    if let Err(error) = session.delete(handle.id().into(), false).await {
        eprintln!("siphon: could not remove torrent from the session: {error:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_storage_errors() {
        assert_eq!(
            classify("No space left on device").kind,
            ErrorKind::DiskFull
        );
        assert_eq!(
            classify("Permission denied (os error 13)").kind,
            ErrorKind::Permission
        );
        assert_eq!(classify("checksum failed").kind, ErrorKind::Storage);
    }
}
