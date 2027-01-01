//! LocalDeck: a project-centric local development control center.
//!
//! React renders; Rust *is* LocalDeck. Layers: `commands` (Tauri IPC) →
//! `services` (orchestration) → `engine` (discovery) / `persistence`
//! (SQLite) / `platform` (OS actions).

pub mod appearance;
pub mod commands;
pub mod engine;
pub mod error;
pub mod mcp;
pub mod models;
pub mod notify;
pub mod persistence;
pub mod platform;
pub mod services;
pub mod shortcut;
pub mod tray;
pub mod tray_panel;
pub mod windows;

use engine::project_detector::DetectorConfig;
use engine::Engine;
use mcp::AgentServer;
use models::Settings;
use persistence::Database;
use services::runtime::Runtime;
use services::scanner::{spawn_scanner, Scanner};
use services::updates;
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Full `AppSnapshot` payload, emitted after a scan (~2 s) while the main window can be seen.
pub const RUNTIME_EVENT: &str = "runtime://updated";
/// Project id payload, emitted when a tray project entry is chosen.
pub const OPEN_PROJECT_EVENT: &str = "ui://open-project";
/// Route payload such as `/tunnels`, emitted when the tray panel opens a page that isn't a project.
pub const OPEN_PAGE_EVENT: &str = "ui://open-page";
/// Emitted by the global shortcut: show the window and open the command palette.
pub const OPEN_PALETTE_EVENT: &str = "ui://open-palette";
/// Emitted when a tray quick action fails (payload: `ErrorPayload`).
pub const ACTION_FAILED_EVENT: &str = "ui://action-failed";
const DATABASE_FILE: &str = "localdeck.db";

fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn,localdeck_lib=info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}

/// The OS is the source of truth for launch-at-login (the user can change it
/// outside the app); keep the stored setting honest.
fn reconcile_autostart(app: &tauri::AppHandle, runtime: &Runtime) {
    let stored = runtime.settings();
    if let Ok(actual) = app.autolaunch().is_enabled() {
        if actual != stored.launch_at_login {
            let corrected = Settings {
                launch_at_login: actual,
                ..stored
            };
            if let Err(err) = runtime.update_settings(corrected) {
                tracing::warn!(%err, "could not store launch-at-login state");
            }
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let data_dir = app.path().app_data_dir()?;
    let home = app.path().home_dir().ok();

    // A database that cannot be opened must not crash the app or pretend to
    // persist: fall back to memory and say so in the scanner status.
    let (db, notice) = match Database::open(&data_dir.join(DATABASE_FILE)) {
        Ok(db) => (db, None),
        Err(err) => {
            tracing::error!(%err, "database unavailable; running without persistence");
            (Database::open_in_memory()?, Some(err.payload()))
        }
    };
    let locations = DetectorConfig::new(home).without_temp_folders();
    let runtime = Arc::new(Runtime::new(db, Engine::new(locations))?);
    if let Some(notice) = notice {
        runtime.set_persistence_notice(notice);
    }
    runtime.set_log_dir(data_dir.join("logs"));
    reconcile_autostart(&handle, &runtime);
    let updated = updates::restarted_to_update(&runtime);

    // First scan before the UI asks, so `get_snapshot` is never empty-but-wrong.
    let mut scanner = Scanner::new();
    let first = scanner.scan_once(&runtime);
    app.manage(runtime.clone());

    let agents = Arc::new(AgentServer::new(runtime.clone(), &data_dir));
    agents.sync();
    app.manage(agents);

    // Resolve the user's login-shell PATH off the scanner thread, so the first
    // Start click does not wait for it. Looking for the tunnel tools needs it first.
    let lookup = runtime.clone();
    std::thread::spawn(move || {
        platform::user_path();
        if let Err(err) = lookup.refresh_tunnels(false) {
            tracing::warn!(%err, "could not look for tunnels");
        }
    });

    // Restore the global shortcut; a failure (taken by another app) is not fatal.
    if let Some(accelerator) = runtime.settings().global_shortcut {
        if let Err(err) = shortcut::apply(&handle, None, Some(&accelerator)) {
            tracing::warn!(%err, "could not register the global shortcut");
        }
    }

    let tray_ok = tray::install(&handle, &first);
    // Startup detections are not alert-worthy.
    runtime.drain_notifications();
    let emitter = handle.clone();
    let alerts = runtime.clone();
    let pacing = runtime.clone();
    spawn_scanner(runtime, scanner, move |snapshot| {
        // Nobody renders the snapshot while no window is on screen; skip the
        // serialisation and IPC. The tray and notifications still update.
        if pacing.pacing.window_active() {
            if let Err(err) = tauri::Emitter::emit(&emitter, RUNTIME_EVENT, &*snapshot) {
                tracing::warn!(%err, "could not emit runtime update");
            }
        }
        tray::refresh(&emitter, &snapshot);
        notify::deliver(&emitter, &alerts.drain_notifications());
        windows::release_unused(&emitter);
    })?;

    updates::schedule(handle.clone());

    // Launched at login (`--hidden`) with a tray: stay out of the way, without a window at all.
    // A restart repeats the arguments, but whoever asked for an update wants to see LocalDeck again.
    let start_hidden = !updated && std::env::args().any(|arg| arg == "--hidden");
    if start_hidden && tray_ok {
        windows::sync(&handle);
    } else {
        windows::show_main(&handle);
    }
    Ok(())
}

/// The complete IPC surface. Every entry is a narrow, task-specific command.
pub fn register_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    let builder = builder
        .manage(windows::Windows::default())
        .manage(updates::Updates::default());
    builder.invoke_handler(tauri::generate_handler![
        commands::get_snapshot,
        commands::get_settings,
        commands::update_settings,
        commands::get_agent_setup,
        commands::list_editors,
        commands::list_terminals,
        commands::set_project_override,
        commands::set_component_kind,
        commands::set_project_favorite,
        commands::ignore_project,
        commands::forget_project,
        commands::forget_stopped_projects,
        commands::refresh_project,
        commands::list_project_scripts,
        commands::get_project_icon,
        commands::set_primary_command,
        commands::dismiss_attention,
        commands::start_project,
        commands::restart_project,
        commands::stop_project,
        commands::force_stop_project,
        commands::terminate_process,
        commands::force_kill_process,
        commands::open_project_url,
        commands::open_port_url,
        commands::open_project_folder,
        commands::open_project_editor,
        commands::open_project_terminal,
        commands::open_process_cwd,
        commands::set_launch_profiles,
        commands::suggest_free_port,
        commands::pick_and_add_project,
        commands::export_overrides,
        commands::import_overrides,
        commands::list_activity,
        commands::clear_activity,
        commands::share_port,
        commands::run_named_tunnel,
        commands::stop_tunnel,
        commands::refresh_tunnels,
        commands::get_tunnel_log,
        commands::open_tunnel_url,
        commands::open_tunnel_setup,
        commands::get_tunnel_qr,
        commands::list_remotes,
        commands::list_remote_candidates,
        commands::add_remote,
        commands::remove_remote,
        commands::refresh_remote,
        commands::open_remote_address,
        commands::get_update_status,
        commands::check_for_updates,
        commands::download_update,
        commands::restart_to_update,
        commands::skip_update,
        commands::open_update_release,
        commands::set_remote_alias,
        commands::order_remotes,
        commands::set_remote_agent_access,
        commands::set_remote_project_name,
        commands::set_remote_project_favorite,
        commands::forget_remote_project,
        commands::list_remote_project_scripts,
        commands::set_remote_primary_command,
        commands::set_remote_launch_profiles,
        commands::start_remote_project,
        commands::control_remote,
        commands::cancel_remote_action,
        commands::read_remote_log,
        commands::suggest_remote_free_port,
        commands::list_remote_activity,
        commands::clear_remote_activity,
        commands::share_remote_port,
        commands::run_remote_tunnel,
        commands::stop_remote_tunnel,
        commands::get_remote_address_qr,
        commands::sign_in_tool,
        commands::cancel_sign_in,
        commands::prepare_domain,
        commands::check_domain,
        commands::open_access_settings,
        commands::share_on_domain,
        commands::get_local_services,
        commands::control_local_service,
        commands::cancel_local_service_action,
        commands::read_local_service_log,
        commands::show_main_window,
        commands::show_main_page,
        commands::page_visibility_changed,
        commands::hide_tray_panel,
        commands::resize_tray_panel,
        commands::quit_app,
    ])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_tracing();
    let app = register_commands(tauri::Builder::default())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(shortcut::plugin())
        .plugin(windows::memory())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        // Used from Rust only: no capability lets a page call it.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match (window.label(), event) {
                // Closing the window keeps LocalDeck scanning from the tray.
                (windows::MAIN, WindowEvent::CloseRequested { api, .. })
                    if tray::is_available(app) =>
                {
                    api.prevent_close();
                    windows::close_main(app);
                }
                // One that has the keyboard can be seen, whatever its page said last.
                (windows::MAIN, WindowEvent::Focused(true)) => windows::set_covered(app, false),
                (windows::MAIN, WindowEvent::Focused(false) | WindowEvent::Resized(_)) => {
                    windows::sync(app);
                }
                // Like a menu, the panel goes away when the user turns to something else.
                (tray_panel::LABEL, WindowEvent::Focused(false)) => tray_panel::blurred(app),
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building LocalDeck");

    app.run(|handle, event| match event {
        // The last window is gone, but the tray is still there.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if tray::is_available(handle) => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::show_main(handle),
        RunEvent::Exit => {
            if let Some(agents) = handle.try_state::<Arc<AgentServer>>() {
                agents.close();
            }
            if let Some(runtime) = handle.try_state::<Arc<Runtime>>() {
                runtime.end_tunnels();
                runtime.close_remotes();
            }
        }
        _ => {}
    });
}
