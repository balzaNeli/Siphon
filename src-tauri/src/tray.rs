use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;

use crate::state::AppState;

const MENU_SHOW: &str = "show";
const MENU_PAUSE_ALL: &str = "pause_all";
const MENU_RESUME_ALL: &str = "resume_all";
const MENU_QUIT: &str = "quit";
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

pub fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, MENU_SHOW, "Mostrar Siphon", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, MENU_PAUSE_ALL, "Pausar todos", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, MENU_RESUME_ALL, "Retomar todos", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Sair", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &resume, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_SHOW => {
                if let Some(window) = app.get_webview_window("main") {
                    crate::events::report_failure("mostrar janela", window.show());
                    crate::events::report_failure("focar janela", window.set_focus());
                }
            }
            MENU_PAUSE_ALL => {
                if let Some(state) = app.try_state::<AppState>() {
                    let queue = state.queue.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(error) = queue.pause_all().await {
                            eprintln!("siphon: pause all failed: {error}");
                        }
                    });
                }
            }
            MENU_RESUME_ALL => {
                if let Some(state) = app.try_state::<AppState>() {
                    let queue = state.queue.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(error) = queue.resume_all().await {
                            eprintln!("siphon: resume all failed: {error}");
                        }
                    });
                }
            }
            MENU_QUIT => {
                // Pause running downloads first so their progress is saved, then quit.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(state) = app.try_state::<AppState>() {
                        if !state.queue.shutdown(SHUTDOWN_TIMEOUT).await {
                            eprintln!("siphon: prazo de encerramento esgotado, progresso pode estar pendente");
                            app.exit(1);
                            return;
                        }
                    }
                    app.exit(0);
                });
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn hide_on_close(window: &tauri::WebviewWindow) {
    let handle = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            crate::events::report_failure("ocultar janela", handle.hide());
        }
    });
}
