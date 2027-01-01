use super::blocking;
use crate::error::AppResult;
use crate::models::{Remote, RemoteCandidate, RemoteId, RemoteSnapshot};
use crate::services::runtime::Runtime;
use std::sync::Arc;
use tauri::State;

type Rt<'a> = State<'a, Arc<Runtime>>;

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
