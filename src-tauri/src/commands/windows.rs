//! What the page may do with its own window.

use crate::windows;
use tauri::{AppHandle, Runtime as TauriRuntime};

/// The main window's page came into sight, or went out of it: covered, on another desktop, …
#[tauri::command]
pub fn page_visibility_changed<R: TauriRuntime>(app: AppHandle<R>, visible: bool) {
    windows::set_covered(&app, !visible);
}
