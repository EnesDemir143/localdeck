use super::blocking;
use crate::error::AppResult;
use crate::models::{DomainCheck, DomainShareRequest, ShareRequest, TunnelLogLine, TunnelToolId};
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

/// Opens the tool's login page in the browser.
#[tauri::command]
pub async fn sign_in_tool(runtime: Rt<'_>, tool: TunnelToolId) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.sign_in_tool(tool)).await
}

#[tauri::command]
pub async fn cancel_sign_in(runtime: Rt<'_>, tool: TunnelToolId) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.cancel_sign_in(tool)).await
}

/// Reserves an address in the user's Cloudflare account. Nothing is connected to it yet.
#[tauri::command]
pub async fn prepare_domain(runtime: Rt<'_>, host_name: String) -> AppResult<DomainCheck> {
    blocking(&runtime, move |rt| rt.prepare_domain(&host_name)).await
}

/// Opens the address without signing in, and says whether Cloudflare Access answers.
#[tauri::command]
pub async fn check_domain(runtime: Rt<'_>, host_name: String) -> AppResult<DomainCheck> {
    blocking(&runtime, move |rt| rt.check_domain(&host_name)).await
}

#[tauri::command]
pub async fn open_access_settings(runtime: Rt<'_>) -> AppResult<()> {
    blocking(&runtime, |rt| rt.open_access_settings()).await
}

#[tauri::command]
pub async fn share_on_domain(runtime: Rt<'_>, request: DomainShareRequest) -> AppResult<String> {
    blocking(&runtime, move |rt| rt.share_on_domain(request)).await
}
