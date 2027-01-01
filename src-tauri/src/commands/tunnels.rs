use super::blocking;
use crate::error::AppResult;
use crate::models::{ShareRequest, TunnelLogLine};
use crate::services::runtime::Runtime;
use std::sync::Arc;
use tauri::State;

type Rt<'a> = State<'a, Arc<Runtime>>;

#[tauri::command]
pub async fn share_port(runtime: Rt<'_>, request: ShareRequest) -> AppResult<String> {
    blocking(&runtime, move |rt| rt.share_port(request)).await
}

#[tauri::command]
pub async fn run_named_tunnel(
    runtime: Rt<'_>,
    tunnel_id: String,
    even_if_elsewhere: bool,
) -> AppResult<()> {
    blocking(&runtime, move |rt| {
        rt.run_named_tunnel(&tunnel_id, even_if_elsewhere)
    })
    .await
}

#[tauri::command]
pub async fn stop_tunnel(runtime: Rt<'_>, tunnel_id: String) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.stop_tunnel(&tunnel_id)).await
}

/// With `account`, also asks the user's Cloudflare account for its named tunnels.
#[tauri::command]
pub async fn refresh_tunnels(runtime: Rt<'_>, account: bool) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.refresh_tunnels(account)).await
}

#[tauri::command]
pub async fn get_tunnel_log(runtime: Rt<'_>, tunnel_id: String) -> AppResult<Vec<TunnelLogLine>> {
    blocking(&runtime, move |rt| rt.tunnel_log(&tunnel_id)).await
}

#[tauri::command]
pub async fn open_tunnel_url(runtime: Rt<'_>, tunnel_id: String, route: usize) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.open_tunnel_url(&tunnel_id, route)).await
}

#[tauri::command]
pub async fn open_tunnel_setup(runtime: Rt<'_>, tunnel_id: String) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.open_tunnel_setup(&tunnel_id)).await
}

#[tauri::command]
pub async fn get_tunnel_qr(runtime: Rt<'_>, tunnel_id: String, route: usize) -> AppResult<String> {
    blocking(&runtime, move |rt| rt.tunnel_qr(&tunnel_id, route)).await
}
