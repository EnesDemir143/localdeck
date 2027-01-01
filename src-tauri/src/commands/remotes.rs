use super::blocking;
use crate::error::AppResult;
use crate::models::{
    ActionOutcome, ControlAction, ControlTarget, LaunchProfileInput, ProjectScripts, Remote,
    RemoteActivityEvent, RemoteAgentAccess, RemoteCandidate, RemoteId, RemoteShareRequest,
    RemoteSnapshot, ServiceLog,
};
use crate::services::remote::Actor;
use crate::services::runtime::Runtime;
use std::sync::Arc;
use tauri::State;

type Rt<'a> = State<'a, Arc<Runtime>>;

/// As many as the page shows.
const LOG_LINES: usize = 500;

#[tauri::command]
pub async fn list_remotes(runtime: Rt<'_>) -> AppResult<Vec<Remote>> {
    blocking(&runtime, |rt| rt.list_remotes()).await
}

/// Hosts from the user's SSH config.
#[tauri::command]
pub async fn list_remote_candidates(runtime: Rt<'_>) -> AppResult<Vec<RemoteCandidate>> {
    blocking(&runtime, |rt| rt.remote_candidates()).await
}

/// Connects once; a server that can't be read is not added.
#[tauri::command]
pub async fn add_remote(runtime: Rt<'_>, target: String) -> AppResult<Remote> {
    blocking(&runtime, move |rt| rt.add_remote(&target)).await
}

#[tauri::command]
pub async fn remove_remote(runtime: Rt<'_>, remote_id: RemoteId) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.remove_remote(remote_id)).await
}

/// Connects and reads the server anew.
#[tauri::command]
pub async fn refresh_remote(runtime: Rt<'_>, remote_id: RemoteId) -> AppResult<RemoteSnapshot> {
    blocking(&runtime, move |rt| rt.refresh_remote(remote_id)).await
}

/// Opens an address of the last snapshot in the browser.
#[tauri::command]
pub async fn open_remote_address(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    address_id: String,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.open_remote_address(remote_id, &address_id)
    })
    .await
}

/* What the user decided about a remote */

#[tauri::command]
pub async fn set_remote_alias(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    alias: Option<String>,
) -> AppResult<Remote> {
    blocking(&runtime, move |rt| rt.set_remote_alias(remote_id, alias)).await
}

#[tauri::command]
pub async fn order_remotes(runtime: Rt<'_>, remote_ids: Vec<RemoteId>) -> AppResult<Vec<Remote>> {
    blocking(&runtime, move |rt| rt.order_remotes(&remote_ids)).await
}

#[tauri::command]
pub async fn set_remote_agent_access(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    access: RemoteAgentAccess,
) -> AppResult<Remote> {
    blocking(&runtime, move |rt| {
        rt.set_remote_agent_access(remote_id, access)
    })
    .await
}

/* Its projects */

#[tauri::command]
pub async fn set_remote_project_name(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
    name: Option<String>,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.set_remote_project_name(remote_id, &project_id, name)
    })
    .await
}

#[tauri::command]
pub async fn set_remote_project_favorite(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
    favorite: bool,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.set_remote_project_favorite(remote_id, &project_id, favorite)
    })
    .await
}

#[tauri::command]
pub async fn forget_remote_project(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.forget_remote_project(remote_id, &project_id)
    })
    .await
}

/// Reads the project's files on the server for the commands they offer.
#[tauri::command]
pub async fn list_remote_project_scripts(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
) -> AppResult<ProjectScripts> {
    blocking(&runtime, move |rt| {
        rt.remote_project_scripts(remote_id, &project_id)
    })
    .await
}

/// `option_id` is one of `list_remote_project_scripts`; `null` clears it.
#[tauri::command]
pub async fn set_remote_primary_command(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
    option_id: Option<String>,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.set_remote_primary_command(remote_id, &project_id, option_id)
    })
    .await
}

#[tauri::command]
pub async fn set_remote_launch_profiles(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
    profiles: Vec<LaunchProfileInput>,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.set_remote_launch_profiles(remote_id, &project_id, profiles)
    })
    .await
}

/* Actions */

#[tauri::command]
pub async fn start_remote_project(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    project_id: String,
    profile_id: Option<String>,
    port: Option<u16>,
    restart: Option<bool>,
) -> AppResult<ActionOutcome> {
    blocking(&runtime, move |rt| {
        rt.start_or_restart_remote_project(
            Actor::User,
            remote_id,
            &project_id,
            profile_id,
            port,
            restart.unwrap_or(false),
        )
    })
    .await
}

/// Starts, stops or restarts a project, a container or a unit, and waits for the server to show it.
#[tauri::command]
pub async fn control_remote(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    target: ControlTarget,
    action: ControlAction,
) -> AppResult<ActionOutcome> {
    blocking(&runtime, move |rt| {
        rt.control_remote(Actor::User, remote_id, &target, action)
    })
    .await
}

#[tauri::command]
pub async fn cancel_remote_action(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    target: ControlTarget,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.cancel_remote_action(remote_id, &target)
    })
    .await
}

#[tauri::command]
pub async fn read_remote_log(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    target: ControlTarget,
) -> AppResult<ServiceLog> {
    blocking(&runtime, move |rt| {
        rt.read_remote_log(Actor::User, remote_id, &target, LOG_LINES)
    })
    .await
}

#[tauri::command]
pub async fn suggest_remote_free_port(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    preferred: u16,
) -> AppResult<u16> {
    blocking(&runtime, move |rt| {
        rt.suggest_remote_free_port(remote_id, preferred)
    })
    .await
}

#[tauri::command]
pub async fn list_remote_activity(
    runtime: Rt<'_>,
    remote_id: RemoteId,
) -> AppResult<Vec<RemoteActivityEvent>> {
    blocking(&runtime, move |rt| rt.list_remote_activity(remote_id)).await
}

#[tauri::command]
pub async fn clear_remote_activity(runtime: Rt<'_>, remote_id: RemoteId) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.clear_remote_activity(remote_id)).await
}

/* Tunnels */

#[tauri::command]
pub async fn share_remote_port(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    request: RemoteShareRequest,
) -> AppResult<String> {
    blocking(&runtime, move |rt| {
        rt.share_remote_port(Actor::User, remote_id, request)
            .map(|done| done.id)
    })
    .await
}

#[tauri::command]
pub async fn run_remote_tunnel(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    tunnel_id: String,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.run_remote_tunnel(Actor::User, remote_id, &tunnel_id)
    })
    .await
}

/// `tunnel_id` is one of a tunnel, or of an address that LocalDeck published.
#[tauri::command]
pub async fn stop_remote_tunnel(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    tunnel_id: String,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.stop_remote_tunnel(Actor::User, remote_id, &tunnel_id)
            .map(drop)
    })
    .await
}

#[tauri::command]
pub async fn get_remote_address_qr(
    runtime: Rt<'_>,
    remote_id: RemoteId,
    address_id: String,
) -> AppResult<String> {
    blocking(&runtime, move |rt| {
        rt.remote_address_qr(remote_id, &address_id)
    })
    .await
}
