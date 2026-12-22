use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use siphon_media::MediaEngine;
use siphon_queue::manager::QueueManager;
use siphon_store::db::Database;

pub struct AppState {
    pub queue: Arc<QueueManager>,
    pub db: Arc<Database>,
    /// Mirrors the setting so the clipboard poller does not query SQLite every tick.
    pub clipboard_monitoring: Arc<AtomicBool>,
    /// Kept to apply yt-dlp/FFmpeg paths changed in the settings and report their status.
    pub media: Arc<MediaEngine>,
    /// Canonical paths of `.txt` files dropped onto the window via the OS drag-drop event.
    /// Consumed once by `read_text_file` so the webview cannot read arbitrary files.
    pub allowed_drop_paths: Mutex<HashSet<PathBuf>>,
}
