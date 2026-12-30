use siphon_core::state::DownloadState;
use siphon_queue::manager::QueueEvent;
use siphon_queue::telemetry::TelemetryBatch;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::broadcast;

use crate::dto::StateEvent;
use crate::state::AppState;

/// Do not include payloads, clipboard contents or local paths in diagnostics.
pub(crate) fn report_failure<T, E>(operation: &str, result: Result<T, E>) {
    if result.is_err() {
        eprintln!("siphon: falha ao {operation}");
    }
}

fn open_completed_folder(app: &AppHandle, id: uuid::Uuid) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    match state.db.get_settings() {
        Ok(settings) if settings.open_folder_on_complete => (),
        Ok(_) => return,
        Err(_) => {
            eprintln!("siphon: falha ao consultar preferências");
            return;
        }
    }
    match state.db.get_download(id) {
        Ok(Some(record)) => report_failure(
            "abrir pasta de destino",
            app.opener()
                .open_path(record.dir.to_string_lossy().to_string(), None::<&str>),
        ),
        Ok(None) => (),
        Err(_) => eprintln!("siphon: falha ao consultar download concluído"),
    }
}

pub fn forward_queue_events(app: &AppHandle, mut events: broadcast::Receiver<QueueEvent>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(QueueEvent::StateChanged { id, state, error }) => {
                    if state == DownloadState::Completed {
                        open_completed_folder(&app, id);
                    }
                    report_failure(
                        "emitir estado",
                        app.emit(
                            "download:state",
                            StateEvent {
                                id: id.to_string(),
                                state,
                                error,
                            },
                        ),
                    );
                }
                // Some state changes were dropped: have the UI reload the list from the store.
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    crate::events::report_failure(
                        "solicitar sincronização",
                        app.emit("downloads:resync", ()),
                    );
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
                    crate::events::report_failure(
                        "emitir telemetria",
                        app.emit("telemetry:batch", batch),
                    );
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}
