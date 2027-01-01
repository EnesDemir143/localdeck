//! LocalDeck's windows: the main one and the tray panel. A web page takes about 100 MB even while
//! nobody looks at it, so each window is created when it is needed and let go of once it hasn't
//! been used for a while. The scanner is told whether any of them can be seen.
//!
//! Windows are opened and let go of on the main thread only.

use crate::models::ProjectId;
use crate::services::runtime::{lock, Runtime};
use crate::{
    appearance, tray_panel, OPEN_PAGE_EVENT, OPEN_PALETTE_EVENT, OPEN_PROJECT_EVENT, RUNTIME_EVENT,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::plugin::TauriPlugin;
use tauri::{
    AppHandle, Emitter, Manager, Runtime as TauriRuntime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// Label of the main window; the config and `capabilities/default.json` refer to it.
pub const MAIN: &str = "main";
/// An unused window stays this long, so that opening it again soon is instant.
const KEEP_UNUSED: Duration = Duration::from_secs(60);
/// What LocalDeck remembers of the main window between launches.
const REMEMBERED: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

/// Managed by the app: what the windows themselves can't tell.
#[derive(Default)]
pub struct Windows(Mutex<State>);

#[derive(Default)]
struct State {
    /// Since when a window hasn't been used, by label. One that is in use isn't listed.
    unused_since: HashMap<&'static str, Instant>,
    /// The main window's page reports that nobody can see it: covered, on another desktop, …
    covered: bool,
    /// Where the main window was when it was let go of, such as `/projects/3`.
    last_page: Option<String>,
}

impl State {
    fn overdue(&self, now: Instant) -> Vec<&'static str> {
        self.unused_since
            .iter()
            .filter(|(_, since)| now.duration_since(**since) >= KEEP_UNUSED)
            .map(|(label, _)| *label)
            .collect()
    }
}

fn state<R: TauriRuntime, T>(app: &AppHandle<R>, work: impl FnOnce(&mut State) -> T) -> T {
    work(&mut lock(&app.state::<Windows>().0))
}

/// Remembers the main window's size and place. The tray panel always opens under its icon.
pub fn memory<R: TauriRuntime>() -> TauriPlugin<R> {
    tauri_plugin_window_state::Builder::default()
        .with_state_flags(REMEMBERED)
        .with_denylist(&[tray_panel::LABEL])
        .build()
}

/// Creates the main window as configured, on `page` of the UI.
fn create<R: TauriRuntime>(app: &AppHandle<R>, page: &str) -> tauri::Result<WebviewWindow<R>> {
    let mut config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .cloned()
        .ok_or(tauri::Error::WindowNotFound)?;
    config.url = WebviewUrl::App(format!("index.html#{page}").into());
    config.theme = appearance::initial(app);
    WebviewWindowBuilder::from_config(app, &config)?.build()
}

/// Brings the main window to the front and returns whether it was there already. If it wasn't, it
/// is created on the page `choose` makes of the one it was last on.
fn raise<R: TauriRuntime>(app: &AppHandle<R>, choose: impl FnOnce(String) -> String) -> bool {
    let existing = app.get_webview_window(MAIN);
    let existed = existing.is_some();
    let window = existing.map_or_else(
        || {
            let last = state(app, |state| state.last_page.take());
            create(app, &choose(last.unwrap_or_else(|| "/".to_string())))
        },
        Ok,
    );
    match window {
        Ok(window) => {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(err) => tracing::error!(%err, "could not open the main window"),
    }
    state(app, |state| state.covered = false);
    set_used(app, MAIN);
    existed
}

pub fn show_main<R: TauriRuntime>(app: &AppHandle<R>) {
    raise(app, |last| last);
}

/// Brings the main window to the front on `project`'s page.
pub fn show_project<R: TauriRuntime>(app: &AppHandle<R>, project: ProjectId) {
    if raise(app, |_| format!("/projects/{project}")) {
        let _ = app.emit(OPEN_PROJECT_EVENT, project);
    }
}

/// A page of the main window that isn't a project's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    Ports,
    Tunnels,
    Settings,
}

impl Page {
    fn route(self) -> &'static str {
        match self {
            Self::Ports => "/ports",
            Self::Tunnels => "/tunnels",
            Self::Settings => "/settings",
        }
    }
}

/// Brings the main window to the front on `page`.
pub fn show_page<R: TauriRuntime>(app: &AppHandle<R>, page: Page) {
    if raise(app, |_| page.route().to_string()) {
        let _ = app.emit(OPEN_PAGE_EVENT, page.route());
    }
}

/// Brings the main window to the front with the command palette open.
pub fn show_palette<R: TauriRuntime>(app: &AppHandle<R>) {
    if raise(app, |last| format!("{last}?palette")) {
        let _ = app.emit(OPEN_PALETTE_EVENT, ());
    }
}

/// The main window's close button: LocalDeck goes on in the tray.
pub fn close_main<R: TauriRuntime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.hide();
    }
    // Also written on exit, but LocalDeck may never get to exit in an orderly way.
    if let Err(err) = app.save_window_state(REMEMBERED) {
        tracing::warn!(%err, "could not remember the window's size and place");
    }
    set_unused(app, MAIN);
}

/// The window `label` is open.
pub fn set_used<R: TauriRuntime>(app: &AppHandle<R>, label: &'static str) {
    state(app, |state| state.unused_since.remove(label));
    sync(app);
}

/// The window `label` was closed, or got ready without having been opened yet.
pub fn set_unused<R: TauriRuntime>(app: &AppHandle<R>, label: &'static str) {
    state(app, |state| {
        state.unused_since.insert(label, Instant::now())
    });
    sync(app);
}

/// Whether the main window's page can be seen at all.
pub fn set_covered<R: TauriRuntime>(app: &AppHandle<R>, covered: bool) {
    state(app, |state| state.covered = covered);
    sync(app);
}

/// Lets go of windows that haven't been used for a while. Called after every scan.
pub fn release_unused<R: TauriRuntime>(app: &AppHandle<R>) {
    let overdue = |app: &AppHandle<R>| state(app, |state| state.overdue(Instant::now()));
    if overdue(app).is_empty() {
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        // Asked again: one of them may have been opened meanwhile.
        for label in overdue(&handle) {
            let window = handle.get_webview_window(label);
            let page = window
                .as_ref()
                .filter(|_| label == MAIN)
                .and_then(|window| window.url().ok())
                .and_then(|url| url.fragment().map(str::to_owned));
            state(&handle, |state| {
                state.unused_since.remove(label);
                if label == MAIN {
                    state.last_page = page;
                }
            });
            if let Some(Err(err)) = window.map(|window| window.destroy()) {
                tracing::warn!(%err, label, "could not let go of the window");
            }
        }
    });
}

/// Tells the scanner whether anybody can see a window. When one comes into sight the UI gets the
/// cached snapshot right away plus a fresh scan, instead of waiting for the slow background cadence.
pub fn sync<R: TauriRuntime>(app: &AppHandle<R>) {
    let Some(runtime) = app.try_state::<Arc<Runtime>>() else {
        return;
    };
    let on_screen = |label| {
        app.get_webview_window(label).is_some_and(|window| {
            window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
        })
    };
    let covered = state(app, |state| state.covered);
    let active = (!covered && on_screen(MAIN)) || on_screen(tray_panel::LABEL);
    let was = runtime.pacing.window_active();
    runtime.pacing.set_window_active(active);
    if active && !was {
        let _ = app.emit(RUNTIME_EVENT, &*runtime.snapshot());
        runtime.request_scan();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};
    use tauri::utils::config::WindowConfig;

    /// An app that has a main window in its config but hasn't opened it.
    fn app() -> tauri::App<MockRuntime> {
        let mut context = mock_context(noop_assets());
        context.config_mut().app.windows.push(WindowConfig {
            label: MAIN.to_string(),
            create: false,
            ..Default::default()
        });
        mock_builder()
            .manage(Windows::default())
            .build(context)
            .unwrap()
    }

    fn page(app: &tauri::App<MockRuntime>) -> String {
        let url = app.get_webview_window(MAIN).unwrap().url().unwrap();
        url.fragment().unwrap().to_string()
    }

    #[test]
    fn a_window_that_is_not_there_is_created_where_it_is_wanted() {
        let app = app();
        assert!(
            app.get_webview_window(MAIN).is_none(),
            "not before it is needed"
        );
        show_project(app.handle(), 7);
        assert_eq!(page(&app), "/projects/7");
    }

    #[test]
    fn a_window_comes_back_where_it_was_and_the_shortcut_adds_the_palette() {
        for (open, expected) in [
            (show_main as fn(&AppHandle<MockRuntime>), "/projects/3"),
            (show_palette, "/projects/3?palette"),
        ] {
            let app = app();
            state(app.handle(), |state| {
                state.last_page = Some("/projects/3".to_string())
            });
            open(app.handle());
            assert_eq!(page(&app), expected);
        }
    }

    #[test]
    fn only_windows_left_unused_long_enough_are_let_go_of() {
        let now = Instant::now();
        let mut state = State::default();
        state.unused_since.insert(MAIN, now);
        state
            .unused_since
            .insert(tray_panel::LABEL, now + Duration::from_secs(30));
        assert!(state.overdue(now + KEEP_UNUSED / 2).is_empty());
        assert_eq!(state.overdue(now + KEEP_UNUSED), [MAIN]);
        assert_eq!(state.overdue(now + KEEP_UNUSED * 2).len(), 2);
    }
}
