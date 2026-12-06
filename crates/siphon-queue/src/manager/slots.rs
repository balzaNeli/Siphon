//! Commands aimed at a download that is already running or about to run.

use std::path::PathBuf;
use std::sync::Arc;

use siphon_core::engine::DownloadControlHandle;
use tokio::sync::Notify;

/// Files of a download whose record was already deleted, so the runner can clean them up.
#[derive(Debug, Clone)]
pub(crate) struct RemovedFiles {
    pub dir: PathBuf,
    pub filename: String,
    pub completed: bool,
    pub delete_file: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Request {
    Pause,
    Cancel,
    Restart,
    Remove(RemovedFiles),
}

impl Request {
    fn priority(&self) -> u8 {
        match self {
            Self::Pause => 0,
            Self::Cancel => 1,
            Self::Restart => 2,
            Self::Remove(_) => 3,
        }
    }
}

/// A download between dispatch and the end of its engine run. Commands received before
/// the engine hands back its control channel are kept and applied as soon as it does,
/// so a pause or cancel during probing is never lost.
#[derive(Default)]
pub(crate) struct ActiveSlot {
    control: Option<DownloadControlHandle>,
    request: Option<Request>,
    wake: Arc<Notify>,
}

impl ActiveSlot {
    pub fn request(&mut self, request: Request) {
        let stronger = self
            .request
            .as_ref()
            .is_none_or(|current| request.priority() >= current.priority());
        if stronger {
            self.request = Some(request);
        }
        self.apply();
        self.wake.notify_one();
    }

    pub fn attach(&mut self, control: DownloadControlHandle) {
        self.control = Some(control);
        self.apply();
    }

    pub fn control(&self) -> Option<&DownloadControlHandle> {
        self.control.as_ref()
    }

    pub fn pending(&self) -> Option<Request> {
        self.request.clone()
    }

    pub fn wake(&self) -> Arc<Notify> {
        Arc::clone(&self.wake)
    }

    fn apply(&self) {
        if let (Some(control), Some(request)) = (&self.control, &self.request) {
            match request {
                Request::Pause => control.pause(),
                Request::Cancel | Request::Restart | Request::Remove(_) => control.cancel(),
            }
        }
    }
}
