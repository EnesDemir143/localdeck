//! Narrow, intention-revealing Tauri commands. There is deliberately no generic
//! "execute this string" command: every command maps to one product action and
//! resolves paths/commands from Rust-owned state, never from frontend input.

mod actions;
mod activity;
mod agent;
mod processes;
mod projects;
mod remotes;
mod services;
mod settings;
mod transfer;
mod tunnels;
mod updates;
mod windows;

pub use actions::*;
pub use activity::*;
pub use agent::*;
pub use processes::*;
pub use projects::*;
pub use remotes::*;
pub use services::*;
pub use settings::*;
pub use transfer::*;
pub use tunnels::*;
pub use updates::*;
pub use windows::*;

use crate::error::{AppError, AppResult};
use crate::services::runtime::Runtime;
use std::sync::Arc;

/// Runs possibly-blocking service work off the async executor threads.
pub(crate) async fn blocking<T, F>(runtime: &Arc<Runtime>, work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Runtime) -> AppResult<T> + Send + 'static,
{
    let runtime = runtime.clone();
    tauri::async_runtime::spawn_blocking(move || work(&runtime))
        .await
        .map_err(|err| AppError::Internal(err.to_string()))?
}
