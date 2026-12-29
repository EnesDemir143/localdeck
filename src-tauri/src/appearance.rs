//! Native appearance follows LocalDeck's theme setting: the glass behind the UI, menus and dialogs
//! would otherwise stay light under a dark UI (or the other way round).

use crate::models::Theme;
use crate::services::runtime::Runtime;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Runtime as TauriRuntime};

/// `System` leaves the choice to the OS.
fn native(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// What a new window has to start with for its first frame to be right.
pub fn initial<R: TauriRuntime>(app: &AppHandle<R>) -> Option<tauri::Theme> {
    let runtime = app.try_state::<Arc<Runtime>>()?;
    native(runtime.settings().theme)
}

/// Applies `theme` to the windows there are.
pub fn apply<R: TauriRuntime>(app: &AppHandle<R>, theme: Theme) {
    for window in app.webview_windows().values() {
        if let Err(err) = window.set_theme(native(theme)) {
            tracing::warn!(%err, "could not apply the theme natively");
        }
    }
}
