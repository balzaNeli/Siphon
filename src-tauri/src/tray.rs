use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;

use crate::state::AppState;

const MENU_SHOW: &str = "show";
const MENU_PAUSE_ALL: &str = "pause_all";
const MENU_RESUME_ALL: &str = "resume_all";
const MENU_QUIT: &str = "quit";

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
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            MENU_PAUSE_ALL => {
                if let Some(state) = app.try_state::<AppState>() {
                    let queue = state.queue.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = queue.pause_all().await;
                    });
                }
            }
            MENU_RESUME_ALL => {
                if let Some(state) = app.try_state::<AppState>() {
                    let queue = state.queue.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = queue.resume_all().await;
                    });
                }
            }
            MENU_QUIT => app.exit(0),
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
            let _ = handle.hide();
        }
    });
}
