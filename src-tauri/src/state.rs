use std::sync::atomic::AtomicBool;
use std::sync::Arc;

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
}
