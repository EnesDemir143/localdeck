//! The output of commands that LocalDeck started, in one bounded file per project.

use super::runtime::Runtime;
use crate::error::{AppError, AppResult};
use crate::models::ProjectId;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLog {
    /// Oldest first, without terminal sequences and known credentials.
    pub lines: Vec<String>,
    /// There are older lines than these.
    pub more: bool,
}

impl Runtime {
    /// Where logs are kept. Without one, output is discarded as before.
    pub fn set_log_dir(&self, _dir: PathBuf) {}

    /// The last `lines` lines. `None` when LocalDeck hasn't started this project.
    pub fn project_log(&self, _id: ProjectId, _lines: usize) -> AppResult<Option<ProjectLog>> {
        Err(AppError::Unsupported("Logs are not available".into()))
    }
}
