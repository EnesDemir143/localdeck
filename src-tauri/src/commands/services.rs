//! The units and containers of this machine, on Linux.

use super::blocking;
use crate::error::AppResult;
use crate::models::{ActionOutcome, ControlAction, ControlTarget, LocalServices, ServiceLog};
use crate::services::runtime::Runtime;
use std::sync::Arc;
use tauri::State;

type Rt<'a> = State<'a, Arc<Runtime>>;

const LOG_LINES: usize = 500;

#[tauri::command]
pub async fn get_local_services(runtime: Rt<'_>) -> AppResult<LocalServices> {
    blocking(&runtime, |rt| rt.local_services()).await
}

#[tauri::command]
pub async fn control_local_service(
    runtime: Rt<'_>,
    target: ControlTarget,
    action: ControlAction,
) -> AppResult<ActionOutcome> {
    blocking(&runtime, move |rt| {
        rt.control_local_service(&target, action)
    })
    .await
}

#[tauri::command]
pub async fn cancel_local_service_action(runtime: Rt<'_>, target: ControlTarget) -> AppResult<()> {
    blocking(&runtime, move |rt| rt.cancel_local_service_action(&target)).await
}

#[tauri::command]
pub async fn read_local_service_log(
    runtime: Rt<'_>,
    target: ControlTarget,
) -> AppResult<ServiceLog> {
    blocking(&runtime, move |rt| {
        rt.read_local_service_log(&target, LOG_LINES)
    })
    .await
}
