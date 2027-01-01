//! Servers reached with the user's own `ssh`. They are only read, never changed.

use super::runtime::Runtime;
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemoteCandidate, RemoteId, RemoteSnapshot};

fn pending<T>() -> AppResult<T> {
    Err(AppError::Unsupported("Remotes are not available".into()))
}

impl Runtime {
    /// By name.
    pub fn list_remotes(&self) -> AppResult<Vec<Remote>> {
        pending()
    }

    pub fn remote_candidates(&self) -> AppResult<Vec<RemoteCandidate>> {
        pending()
    }

    pub fn add_remote(&self, _target: &str) -> AppResult<Remote> {
        pending()
    }

    pub fn remove_remote(&self, _id: RemoteId) -> AppResult<()> {
        pending()
    }

    /// Reads the server now. Callers at the same time share one connection.
    pub fn refresh_remote(&self, _id: RemoteId) -> AppResult<RemoteSnapshot> {
        pending()
    }

    pub fn open_remote_address(&self, _id: RemoteId, _address_id: &str) -> AppResult<()> {
        pending()
    }
}
