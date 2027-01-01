use super::blocking;
use crate::error::AppResult;
use crate::models::UpdateStatus;
use crate::services::runtime::Runtime;
use crate::services::updates;
use std::sync::Arc;
use tauri::{AppHandle, Runtime as TauriRuntime, State};

type Rt<'a> = State<'a, Arc<Runtime>>;

#[tauri::command]
pub async fn get_update_status<R: TauriRuntime>(app: AppHandle<R>) -> AppResult<UpdateStatus> {
    Ok(updates::status(&app))
}

/// Asks GitHub now, whatever the interval. Getting no answer is a status, not an error.
#[tauri::command]
pub async fn check_for_updates<R: TauriRuntime>(app: AppHandle<R>) -> AppResult<UpdateStatus> {
    Ok(updates::check(&app).await)
}

/// `version` is only compared with the one on offer, as proof of what the user agreed to.
#[tauri::command]
pub async fn download_update<R: TauriRuntime>(app: AppHandle<R>, version: String) -> AppResult<()> {
    updates::download(&app, &version).await
}

#[tauri::command]
pub async fn restart_to_update<R: TauriRuntime>(app: AppHandle<R>) -> AppResult<()> {
    updates::restart(&app).await
}

#[tauri::command]
pub async fn skip_update<R: TauriRuntime>(
    app: AppHandle<R>,
    version: String,
) -> AppResult<UpdateStatus> {
    updates::skip(&app, &version)
}

#[tauri::command]
pub async fn open_update_release<R: TauriRuntime>(
    app: AppHandle<R>,
    runtime: Rt<'_>,
) -> AppResult<()> {
    blocking(&runtime, move |_| updates::open_release(&app)).await
}
