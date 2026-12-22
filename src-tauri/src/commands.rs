use std::sync::atomic::Ordering;

use tauri::State;
use tauri_plugin_opener::OpenerExt;
use url::Url;
use uuid::Uuid;

use siphon_core::state::DownloadState;
use siphon_media::{ToolPaths, ToolStatus};
use siphon_store::models::{DownloadRecord, Settings, SettingsPatch};

use crate::dto::{AddOptions, ChunkView, DownloadView};
use crate::source::parse_source;
use crate::state::AppState;

type CommandResult<T> = Result<T, String>;

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn parse_id(id: &str) -> CommandResult<Uuid> {
    Uuid::parse_str(id).map_err(|error| format!("invalid download id: {error}"))
}

fn record(state: &AppState, id: &str) -> CommandResult<DownloadRecord> {
    let id = parse_id(id)?;
    state
        .db
        .get_download(id)
        .map_err(message)?
        .ok_or_else(|| "download not found".to_string())
}

#[tauri::command]
pub async fn download_add(
    state: State<'_, AppState>,
    url: String,
    options: Option<AddOptions>,
) -> CommandResult<DownloadView> {
    let url = parse_source(&url)?;
    let settings = state.queue.settings().map_err(message)?;
    let options = options
        .unwrap_or_default()
        .into_queue(settings.download_dir);
    validate_destination_dir(&options.destination_dir)?;
    let id = state.queue.add(url, options).await.map_err(message)?;
    let record = state
        .db
        .get_download(id)
        .map_err(message)?
        .ok_or_else(|| "download not found".to_string())?;
    Ok(DownloadView::from_record(&record))
}

fn validate_destination_dir(dir: &std::path::Path) -> CommandResult<()> {
    if dir.as_os_str().is_empty() {
        return Err("a pasta de destino não pode ficar vazia".to_string());
    }
    if !dir.is_absolute() {
        return Err("a pasta de destino deve ser um caminho absoluto".to_string());
    }
    let meta = std::fs::metadata(dir)
        .map_err(|_| "a pasta de destino não existe ou não está acessível".to_string())?;
    if !meta.is_dir() {
        return Err("o caminho de destino não é uma pasta".to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn download_pause(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.queue.pause(parse_id(&id)?).await.map_err(message)
}

#[tauri::command]
pub async fn download_resume(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.queue.resume(parse_id(&id)?).await.map_err(message)
}

#[tauri::command]
pub async fn download_cancel(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.queue.cancel(parse_id(&id)?).await.map_err(message)
}

#[tauri::command]
pub async fn download_retry(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.queue.retry(parse_id(&id)?).await.map_err(message)
}

#[tauri::command]
pub async fn download_restart(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.queue.restart(parse_id(&id)?).await.map_err(message)
}

#[tauri::command]
pub async fn download_update_url(
    state: State<'_, AppState>,
    id: String,
    url: String,
) -> CommandResult<()> {
    let url = Url::parse(url.trim()).map_err(message)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("Use uma URL http ou https".to_string());
    }
    state
        .queue
        .update_url(parse_id(&id)?, url)
        .await
        .map_err(message)
}

#[tauri::command]
pub async fn download_remove(
    state: State<'_, AppState>,
    id: String,
    delete_file: bool,
) -> CommandResult<()> {
    state
        .queue
        .remove(parse_id(&id)?, delete_file)
        .await
        .map_err(message)
}

#[tauri::command]
pub async fn download_pause_all(state: State<'_, AppState>) -> CommandResult<()> {
    state.queue.pause_all().await.map_err(message)
}

#[tauri::command]
pub async fn download_resume_all(state: State<'_, AppState>) -> CommandResult<()> {
    state.queue.resume_all().await.map_err(message)
}

/// Removes completed and cancelled downloads from the list (files stay on disk) and
/// returns the ids that were removed.
#[tauri::command]
pub async fn download_clear_finished(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    let cleared = state.queue.clear_finished().await.map_err(message)?;
    Ok(cleared.iter().map(ToString::to_string).collect())
}

#[tauri::command]
pub fn downloads_list(state: State<'_, AppState>) -> CommandResult<Vec<DownloadView>> {
    Ok(state
        .queue
        .list()
        .map_err(message)?
        .iter()
        .map(DownloadView::from_record)
        .collect())
}

#[tauri::command]
pub fn download_chunks(state: State<'_, AppState>, id: String) -> CommandResult<Vec<ChunkView>> {
    let chunks = state.queue.chunks(parse_id(&id)?).map_err(message)?;
    Ok(chunks.iter().map(ChunkView::from).collect())
}

#[tauri::command]
pub fn download_open_file(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    let record = record(&state, &id)?;
    if record.state != DownloadState::Completed {
        return Err("o download ainda não terminou".to_string());
    }
    app.opener()
        .open_path(
            record
                .dir
                .join(&record.filename)
                .to_string_lossy()
                .to_string(),
            None::<&str>,
        )
        .map_err(message)
}

#[tauri::command]
pub fn download_reveal(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<()> {
    let record = record(&state, &id)?;
    app.opener()
        .open_path(record.dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(message)
}

/// Reads a `.txt` list of URLs dropped from the OS. Native drops only carry the
/// path, so the webview cannot read the file itself without a filesystem plugin.
/// Only paths previously delivered by Tauri's native `DragDropEvent::Drop` are accepted.
#[tauri::command]
pub fn read_text_file(state: State<'_, AppState>, path: String) -> CommandResult<String> {
    const MAX_BYTES: u64 = 8 * 1024 * 1024;
    let raw = std::path::Path::new(&path);
    if !raw.is_absolute() {
        return Err("caminho inválido".to_string());
    }
    let is_txt = raw
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"));
    if !is_txt {
        return Err("apenas listas .txt podem ser lidas".to_string());
    }
    let canonical = std::fs::canonicalize(raw).map_err(|_| "arquivo não encontrado".to_string())?;
    let allowed = state
        .allowed_drop_paths
        .lock()
        .map_err(|_| "falha ao validar arquivo".to_string())?
        .remove(&canonical);
    if !allowed {
        return Err(
            "leitura negada: apenas arquivos .txt arrastados para a janela podem ser lidos"
                .to_string(),
        );
    }
    let size = std::fs::metadata(&canonical).map_err(message)?.len();
    if size > MAX_BYTES {
        return Err("lista .txt muito grande".to_string());
    }
    std::fs::read_to_string(&canonical).map_err(message)
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> CommandResult<Settings> {
    state.queue.settings().map_err(message)
}

#[tauri::command]
pub async fn settings_set(
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> CommandResult<Settings> {
    let settings = state.queue.save_settings(patch).await.map_err(message)?;
    state
        .clipboard_monitoring
        .store(settings.clipboard_monitoring, Ordering::SeqCst);
    state.media.configure(ToolPaths {
        yt_dlp: settings.yt_dlp_path.clone(),
        ffmpeg: settings.ffmpeg_path.clone(),
    });
    Ok(settings)
}

/// Whether yt-dlp and FFmpeg were found, and their versions.
#[tauri::command]
pub async fn tools_status(state: State<'_, AppState>) -> CommandResult<ToolStatus> {
    Ok(state.media.status().await)
}

#[cfg(test)]
mod tests {
    use super::validate_destination_dir;
    use std::path::Path;

    #[test]
    fn validates_destination_dir() {
        let tmp = std::env::temp_dir();
        assert!(validate_destination_dir(&tmp).is_ok());
        assert!(validate_destination_dir(Path::new("")).is_err());
        assert!(validate_destination_dir(Path::new("relative/dir")).is_err());
        let missing = tmp.join("siphon-definitely-missing-dir-123456");
        assert!(validate_destination_dir(&missing).is_err());
    }
}
