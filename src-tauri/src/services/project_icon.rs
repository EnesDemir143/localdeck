//! Hands a project's own icon to the UI, which has no file access of its own.

use super::runtime::{lock, Runtime};
use crate::engine::icon::find_icon;
use crate::error::{AppError, AppResult};
use crate::models::ProjectId;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use std::path::PathBuf;

impl Runtime {
    /// The icon as a `data:` URL, or `None` when the project has none.
    pub fn project_icon(&self, id: ProjectId) -> AppResult<Option<String>> {
        let root = lock(&self.state)
            .registry
            .get(&id)
            .map(|entry| PathBuf::from(&entry.record.root_path))
            .ok_or(AppError::ProjectNotFound { id })?;
        Ok(find_icon(&root).map(|icon| {
            let bytes = BASE64_STANDARD.encode(icon.bytes);
            format!("data:{};base64,{bytes}", icon.mime)
        }))
    }
}
