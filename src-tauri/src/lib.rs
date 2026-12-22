mod clipboard;
mod commands;
mod dto;
mod events;
mod source;
mod state;
mod tray;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use siphon_core::http::default_client;
use siphon_core::http::engine::HttpDownloadEngine;
use siphon_core::limiter::SpeedLimiter;
use siphon_core::protocol::Protocol;
use siphon_core::router::EngineRouter;
use siphon_media::{MediaEngine, ToolPaths};
use siphon_queue::manager::{QueueConfig, QueueManager};
use siphon_store::db::Database;
use siphon_torrent::{TorrentConfig, TorrentEngine};
use tauri::Manager;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = Arc::new(Database::open(&data_dir.join("siphon.db"))?);
            let settings = db.get_settings()?;
            let limiter = Arc::new(SpeedLimiter::new(settings.global_speed_limit));
            let http = Arc::new(
                HttpDownloadEngine::new(default_client())
                    .with_connections(settings.connections_per_download)
                    .with_min_chunk(512 * 1024)
                    .with_limiter(limiter.clone()),
            );
            let mut torrent_config = TorrentConfig::desktop(data_dir.join("torrent"));
            torrent_config.port_forwarding = settings.torrent_port_forwarding;
            let torrent = Arc::new(
                TorrentEngine::new(torrent_config, default_client()).with_limiter(limiter.clone()),
            );
            let media = Arc::new(
                MediaEngine::new(ToolPaths {
                    yt_dlp: settings.yt_dlp_path.clone(),
                    ffmpeg: settings.ffmpeg_path.clone(),
                })
                .with_limiter(limiter.clone()),
            );
            let engines = EngineRouter::new(http)
                .with(Protocol::Torrent, torrent)
                .with(Protocol::Media, media.clone());
            let config = QueueConfig {
                max_active_downloads: settings.max_active_downloads,
                connections_per_download: settings.connections_per_download,
                min_chunk_bytes: 512 * 1024,
                max_retries: 5,
                verify_hash_by_default: settings.verify_hash_by_default,
            };
            let queue = Arc::new(QueueManager::new(engines, db.clone(), config, limiter));
            // Recover interrupted rows before starting the dispatch loop so no
            // record is scheduled twice during startup.
            queue.recover()?;
            // `QueueManager::start` spawns Tokio tasks, and the Tauri setup runs on
            // the main thread with no reactor: hand it to the async runtime.
            let queue_for_start = queue.clone();
            tauri::async_runtime::spawn(async move {
                queue_for_start.start();
            });
            events::forward_queue_events(app.handle(), queue.subscribe_events());
            events::forward_telemetry(app.handle(), queue.subscribe_telemetry());
            app.manage(AppState {
                queue,
                db,
                clipboard_monitoring: Arc::new(AtomicBool::new(settings.clipboard_monitoring)),
                media,
                allowed_drop_paths: Mutex::new(HashSet::new()),
            });
            tray::build_tray(app)?;
            clipboard::spawn_clipboard_watcher(app.handle().clone());
            if let Some(window) = app.get_webview_window("main") {
                tray::hide_on_close(&window);
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop {
                        paths, ..
                    }) = event
                    {
                        let state = handle.state::<AppState>();
                        if let Ok(mut allowed) = state.allowed_drop_paths.lock() {
                            for path in paths {
                                let is_txt = path
                                    .extension()
                                    .and_then(|ext| ext.to_str())
                                    .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"));
                                if is_txt {
                                    if let Ok(canonical) = std::fs::canonicalize(path) {
                                        allowed.insert(canonical);
                                    }
                                }
                            }
                        };
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::download_add,
            commands::download_pause,
            commands::download_resume,
            commands::download_cancel,
            commands::download_retry,
            commands::download_restart,
            commands::download_update_url,
            commands::download_remove,
            commands::download_pause_all,
            commands::download_resume_all,
            commands::download_clear_finished,
            commands::downloads_list,
            commands::download_chunks,
            commands::download_open_file,
            commands::download_reveal,
            commands::read_text_file,
            commands::settings_get,
            commands::settings_set,
            commands::tools_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
