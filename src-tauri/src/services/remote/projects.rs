//! What the user decided about the projects of a remote, and which ones are remembered while they
//! don't run.

use super::probe::clean;
use crate::error::{AppError, AppResult};
use crate::models::{RemoteId, RemoteSnapshot, RuntimeStatus};
use crate::persistence::RememberedProject;
use crate::services::runtime::{lock, Runtime};

/// A server could claim any number of projects.
const MAX_SEEN: usize = 200;

impl Runtime {
    /// `None` goes back to the detected name.
    pub fn set_remote_project_name(
        &self,
        id: RemoteId,
        project_id: &str,
        name: Option<String>,
    ) -> AppResult<()> {
        let name = name
            .map(|name| clean(&name))
            .filter(|name| !name.is_empty());
        self.remember_remote_project(id, project_id)?;
        lock(&self.db).set_remote_project_name(id, project_id, name.as_deref())
    }

    pub fn set_remote_project_favorite(
        &self,
        id: RemoteId,
        project_id: &str,
        favorite: bool,
    ) -> AppResult<()> {
        self.remember_remote_project(id, project_id)?;
        lock(&self.db).set_remote_project_favorite(id, project_id, favorite)
    }

    /// Takes a stopped project off the list. Nothing changes on the server.
    pub fn forget_remote_project(&self, id: RemoteId, project_id: &str) -> AppResult<()> {
        self.remote(id)?;
        if let Some(snapshot) = self.last_look_at(id) {
            let mut projects = snapshot.projects.iter();
            let project = projects.find(|project| project.id == project_id);
            let refuse = |reason: &str| Err(AppError::InvalidInput(reason.into()));
            match project {
                Some(project) if project.status != RuntimeStatus::Stopped => {
                    return refuse("This project is running. Stop it first.");
                }
                // The next look would bring it back.
                Some(project) if !project.containers.is_empty() || !project.units.is_empty() => {
                    return refuse("Its containers or services are still on the server.");
                }
                _ => {}
            }
        }
        match lock(&self.db).forget_remote_project(id, project_id)? {
            true => Ok(()),
            false => Err(AppError::InvalidInput(
                "LocalDeck doesn't know this project any more".into(),
            )),
        }
    }

    /// A project without a folder is only stored once there is something to store about it.
    fn remember_remote_project(&self, id: RemoteId, project_id: &str) -> AppResult<()> {
        self.remote(id)?;
        let Some(snapshot) = self.last_look_at(id) else {
            return Ok(());
        };
        let mut projects = snapshot.projects.iter();
        let project = projects.find(|project| project.id == project_id);
        let Some(project) = project.filter(|project| project.root_path.is_none()) else {
            return Ok(());
        };
        let seen = (project.id.as_str(), project.detected_name.as_str(), None);
        lock(&self.db).touch_remote_projects(id, &[seen], snapshot.checked_at)
    }

    /// Remembers what is on the server now, but not again what is only listed because it was before.
    pub(super) fn remember_seen(
        &self,
        snapshot: &RemoteSnapshot,
        known: &[RememberedProject],
    ) -> AppResult<()> {
        let seen: Vec<_> = snapshot
            .projects
            .iter()
            .filter(|project| {
                project.status != RuntimeStatus::Stopped
                    || !project.containers.is_empty()
                    || !project.units.is_empty()
            })
            .filter(|project| {
                project.root_path.is_some() || known.iter().any(|known| known.id == project.id)
            })
            .take(MAX_SEEN)
            .map(|project| {
                let root = project.root_path.as_deref();
                (project.id.as_str(), project.detected_name.as_str(), root)
            })
            .collect();
        lock(&self.db).touch_remote_projects(snapshot.remote_id, &seen, snapshot.checked_at)
    }
}
