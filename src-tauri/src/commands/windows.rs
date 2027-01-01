//! What the pages may do with LocalDeck's own windows.

use crate::error::{AppError, AppResult};
use crate::models::ProjectId;
use crate::{tray_panel, windows};
use tauri::{AppHandle, Runtime as TauriRuntime};

/// Brings the main window to the front, on a project's page when one is given. Not `async`, which
/// would take it off the main thread.
#[tauri::command]
pub fn show_main_window<R: TauriRuntime>(app: AppHandle<R>, project_id: Option<ProjectId>) {
    tray_panel::hide(&app);
    match project_id {
        Some(project) => windows::show_project(&app, project),
        None => windows::show_main(&app),
    }
}

/// Brings the main window to the front on Ports, Tunnels or Settings. Not `async`, as above.
#[tauri::command]
pub fn show_main_page<R: TauriRuntime>(app: AppHandle<R>, page: windows::Page) {
    tray_panel::hide(&app);
    windows::show_page(&app, page);
}

/// The main window's page came into sight, or went out of it: covered, on another desktop, …
#[tauri::command]
pub fn page_visibility_changed<R: TauriRuntime>(app: AppHandle<R>, visible: bool) {
    windows::set_covered(&app, !visible);
}

#[tauri::command]
pub async fn hide_tray_panel<R: TauriRuntime>(app: AppHandle<R>) {
    tray_panel::hide(&app);
}

/// Makes the tray panel as tall as its content (logical pixels).
#[tauri::command]
pub async fn resize_tray_panel<R: TauriRuntime>(app: AppHandle<R>, height: f64) -> AppResult<()> {
    tray_panel::resize(&app, height).map_err(|err| AppError::Internal(err.to_string()))
}

#[tauri::command]
pub async fn quit_app<R: TauriRuntime>(app: AppHandle<R>) {
    app.exit(0);
}
