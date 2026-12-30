//! Commands the user sends to downloads.

use std::time::Duration;

use siphon_core::protocol::Protocol;
use siphon_core::state::DownloadState;
use siphon_core::types::DownloadId;
use url::Url;

use super::slots::{RemovedFiles, Request};
use super::{remove_files, QueueError, QueueManager, SHUTDOWN_POLL};

impl QueueManager {
    pub async fn pause(&self, id: DownloadId) -> Result<(), QueueError> {
        if self.request_if_active(id, Request::Pause) {
            return Ok(());
        }
        let record = self.record(id)?;
        if matches!(
            record.state,
            DownloadState::Queued | DownloadState::AwaitingUrl
        ) {
            self.set_state(id, DownloadState::Paused, None)?;
        }
        Ok(())
    }

    pub async fn resume(&self, id: DownloadId) -> Result<(), QueueError> {
        let record = self.record(id)?;
        if record.state == DownloadState::Paused {
            self.set_state(id, DownloadState::Queued, None)?;
            self.dispatch.notify_one();
        }
        Ok(())
    }

    pub async fn cancel(&self, id: DownloadId) -> Result<(), QueueError> {
        if self.request_if_active(id, Request::Cancel) {
            return Ok(());
        }
        let record = self.record(id)?;
        if !matches!(
            record.state,
            DownloadState::Completed | DownloadState::Cancelled
        ) {
            self.mark_cancelled(&record)?;
        }
        Ok(())
    }

    pub async fn retry(&self, id: DownloadId) -> Result<(), QueueError> {
        let record = self.record(id)?;
        if record.state == DownloadState::Failed {
            self.set_state(id, DownloadState::Queued, None)?;
            self.dispatch.notify_one();
        }
        Ok(())
    }

    /// Discards a download's progress and partial file so it starts over from zero.
    pub async fn restart(&self, id: DownloadId) -> Result<(), QueueError> {
        if self.request_if_active(id, Request::Restart) {
            return Ok(());
        }
        let record = self.record(id)?;
        if matches!(
            record.state,
            DownloadState::Completed | DownloadState::Cancelled
        ) {
            return Err(QueueError::InvalidState(
                "Não é possível reiniciar o download no estado atual".into(),
            ));
        }
        self.reset_and_requeue(&record)
    }

    pub async fn update_url(&self, id: DownloadId, url: Url) -> Result<(), QueueError> {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(QueueError::InvalidUrl(url.to_string()));
        }
        let record = self.record(id)?;
        if record.protocol != Protocol::Http {
            return Err(QueueError::InvalidState(
                "Só é possível alterar a URL de downloads HTTP".into(),
            ));
        }
        if matches!(
            record.state,
            DownloadState::Completed | DownloadState::Cancelled
        ) {
            return Err(QueueError::InvalidState(
                "Não é possível alterar a URL do download no estado atual".into(),
            ));
        }
        self.db.update_download_url(id, url.as_str())?;
        let control = self
            .active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .get(&id)
            .map(|slot| slot.control().cloned());
        match control {
            Some(Some(control)) => control.update_url(url),
            // Still starting: it reads the new url from the record on its next attempt.
            Some(None) => {}
            None => {
                if matches!(
                    record.state,
                    DownloadState::AwaitingUrl | DownloadState::Failed
                ) {
                    self.set_state(id, DownloadState::Queued, None)?;
                    self.dispatch.notify_one();
                }
            }
        }
        Ok(())
    }

    pub async fn remove(&self, id: DownloadId, delete_file: bool) -> Result<(), QueueError> {
        let Some(record) = self.db.get_download(id)? else {
            return Ok(());
        };
        self.db.delete_download(id)?;
        self.aggregator
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .remove(id);
        let removed = RemovedFiles {
            dir: record.dir.clone(),
            filename: record.filename.clone(),
            completed: record.state == DownloadState::Completed,
            delete_file,
        };
        // A running engine still has the file open (Windows refuses to delete it then):
        // the runner removes the files once the engine has stopped.
        if self.request_if_active(id, Request::Remove(removed.clone())) {
            return Ok(());
        }
        remove_files(&removed)?;
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<(), QueueError> {
        let ids: Vec<DownloadId> = self
            .db
            .list_downloads()?
            .into_iter()
            .filter(|record| !record.state.is_terminal())
            .map(|record| record.id)
            .collect();
        for id in ids {
            self.pause(id).await?;
        }
        Ok(())
    }

    pub async fn resume_all(&self) -> Result<(), QueueError> {
        let ids: Vec<DownloadId> = self
            .db
            .list_downloads()?
            .into_iter()
            .filter(|record| record.state == DownloadState::Paused)
            .map(|record| record.id)
            .collect();
        for id in ids {
            self.resume(id).await?;
        }
        Ok(())
    }

    /// Removes every completed or cancelled download from the list, keeping the
    /// files on disk. Failed downloads stay so they can be retried. Returns the ids
    /// that were removed.
    pub async fn clear_finished(&self) -> Result<Vec<DownloadId>, QueueError> {
        let ids: Vec<DownloadId> = self
            .db
            .list_downloads()?
            .into_iter()
            .filter(|record| is_finished(record.state))
            .map(|record| record.id)
            .collect();
        let mut cleared = Vec::with_capacity(ids.len());
        for id in ids {
            // Re-read the state: a restart may have requeued it since the listing.
            let Some(record) = self.db.get_download(id)? else {
                continue;
            };
            if !is_finished(record.state) {
                continue;
            }
            self.remove(id, false).await?;
            cleared.push(id);
        }
        Ok(cleared)
    }

    /// Stops dispatch permanently. A false result means progress may still be pending.
    pub async fn shutdown(&self, timeout: Duration) -> bool {
        self.permits.close();
        for slot in self
            .active
            .lock()
            .unwrap_or_else(siphon_core::recover_lock)
            .values_mut()
        {
            slot.request(Request::Pause);
        }
        tokio::time::timeout(timeout, async {
            while !self
                .active
                .lock()
                .unwrap_or_else(siphon_core::recover_lock)
                .is_empty()
            {
                tokio::time::sleep(SHUTDOWN_POLL).await;
            }
        })
        .await
        .is_ok()
    }
}

/// States the "clear finished" action forgets: done, or given up on by the user.
fn is_finished(state: DownloadState) -> bool {
    matches!(state, DownloadState::Completed | DownloadState::Cancelled)
}
