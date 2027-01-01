//! Addresses on the user's own domain, and whether Cloudflare Access protects them.

use crate::error::{AppError, AppResult};
use crate::models::{DomainCheck, DomainShareRequest};
use crate::services::runtime::Runtime;

fn not_built() -> AppError {
    AppError::Unsupported("Not built yet".into())
}

impl Runtime {
    /// Reserves the address in the user's account: a tunnel and a DNS record. Nothing is connected.
    pub fn prepare_domain(&self, _host_name: &str) -> AppResult<DomainCheck> {
        Err(not_built())
    }

    pub fn check_domain(&self, _host_name: &str) -> AppResult<DomainCheck> {
        Err(not_built())
    }

    /// Opens Cloudflare's dashboard where the rule is made.
    pub fn open_access_settings(&self) -> AppResult<()> {
        Err(not_built())
    }

    /// Returns the tunnel's id.
    pub fn share_on_domain(&self, _request: DomainShareRequest) -> AppResult<String> {
        Err(not_built())
    }
}
