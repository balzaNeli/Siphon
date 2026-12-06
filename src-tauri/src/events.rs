use siphon_core::state::DownloadState;
use siphon_queue::manager::QueueEvent;
use siphon_queue::telemetry::TelemetryBatch;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::broadcast;

use crate::dto::StateEvent;
use crate::state::AppState;

pub fn forward_queue_events(app: &AppHandle, mut events: broadcast::Receiver<QueueEvent>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(QueueEvent::StateChanged { id, state, error }) => {
                    if state == DownloadState::Completed {
                        if let Some(app_state) = app.try_state::<AppState>() {
                            let open_folder = app_state
                                .db
                                .get_settings()
                                .map(|settings| settings.open_folder_on_complete)
                                .unwrap_or(false);
                            if open_folder {
                                if let Ok(Some(record)) = app_state.db.get_download(id) {
                                    let _ = app.opener().open_path(
                                        record.dir.to_string_lossy().to_string(),
                                        None::<&str>,
                                    );
                                }
                            }
                        }
                    }
                    let _ = app.emit(
                        "download:state",
                        StateEvent {
                            id: id.to_string(),
                            state,
                            error,
                        },
                    );
                }
                // Some state changes were dropped: have the UI reload the list from the store.
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    let _ = app.emit("downloads:resync", ());
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

pub fn forward_telemetry(app: &AppHandle, mut telemetry: broadcast::Receiver<TelemetryBatch>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match telemetry.recv().await {
                Ok(batch) => {
                    let _ = app.emit("telemetry:batch", batch);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}
