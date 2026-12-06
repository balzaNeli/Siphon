use siphon_queue::manager::QueueEvent;
use siphon_queue::telemetry::TelemetryBatch;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

use crate::dto::StateEvent;

pub fn forward_queue_events(app: &AppHandle, mut events: broadcast::Receiver<QueueEvent>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(QueueEvent::StateChanged { id, state, error }) => {
                    let _ = app.emit(
                        "download:state",
                        StateEvent {
                            id: id.to_string(),
                            state,
                            error,
                        },
                    );
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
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
