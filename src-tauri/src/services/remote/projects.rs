//! What the user decided about the projects of a remote, and which ones are remembered while they
//! don't run.

use crate::error::{AppError, AppResult};
use crate::models::RemoteId;
use crate::services::runtime::Runtime;

fn not_built() -> AppError {
    AppError::Unsupported("Not built yet".into())
}

impl Runtime {
    /// `None` goes back to the detected name.
    pub fn set_remote_project_name(
        &self,
        _id: RemoteId,
        _project_id: &str,
        _name: Option<String>,
    ) -> AppResult<()> {
        Err(not_built())
    }

    pub fn set_remote_project_favorite(
        &self,
        _id: RemoteId,
        _project_id: &str,
        _favorite: bool,
    ) -> AppResult<()> {
        Err(not_built())
    }

    /// Takes a stopped project off the list. Nothing changes on the server.
    pub fn forget_remote_project(&self, _id: RemoteId, _project_id: &str) -> AppResult<()> {
        Err(not_built())
    }
}
