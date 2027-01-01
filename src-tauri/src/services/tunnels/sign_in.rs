//! Signing `cloudflared` and `tailscale` in through the user's browser.

use crate::error::{AppError, AppResult};
use crate::models::TunnelToolId;
use crate::services::runtime::Runtime;

impl Runtime {
    /// Opens the tool's own login page. `TunnelTool::sign_in` says how it goes.
    pub fn sign_in_tool(&self, _tool: TunnelToolId) -> AppResult<()> {
        Err(AppError::Unsupported("Not built yet".into()))
    }

    pub fn cancel_sign_in(&self, _tool: TunnelToolId) -> AppResult<()> {
        Err(AppError::Unsupported("Not built yet".into()))
    }
}
