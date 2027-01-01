//! Starting and stopping what runs on a remote.

use super::access::Actor;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActionOutcome, ControlAction, ControlTarget, LaunchProfileInput, ProjectScripts, RemoteId,
};
use crate::services::runtime::Runtime;

fn not_built() -> AppError {
    AppError::Unsupported("Not built yet".into())
}

impl Runtime {
    pub fn control_remote(
        &self,
        _actor: Actor,
        _id: RemoteId,
        _target: &ControlTarget,
        _action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        Err(not_built())
    }

    /// With neither a profile nor a port: whatever the project was last started with, or else its
    /// containers and units, or else its primary command.
    pub fn start_remote_project(
        &self,
        _actor: Actor,
        _id: RemoteId,
        _project_id: &str,
        _profile_id: Option<String>,
        _port: Option<u16>,
    ) -> AppResult<ActionOutcome> {
        Err(not_built())
    }

    /// Stops waiting for the action on `target`. What was asked for may still happen.
    pub fn cancel_remote_action(&self, _id: RemoteId, _target: &ControlTarget) -> AppResult<()> {
        Err(not_built())
    }

    pub fn remote_project_scripts(
        &self,
        _id: RemoteId,
        _project_id: &str,
    ) -> AppResult<ProjectScripts> {
        Err(not_built())
    }

    pub fn set_remote_primary_command(
        &self,
        _id: RemoteId,
        _project_id: &str,
        _option: Option<String>,
    ) -> AppResult<()> {
        Err(not_built())
    }

    pub fn set_remote_launch_profiles(
        &self,
        _id: RemoteId,
        _project_id: &str,
        _profiles: Vec<LaunchProfileInput>,
    ) -> AppResult<()> {
        Err(not_built())
    }

    /// Free on the server at this moment; nothing is reserved.
    pub fn suggest_remote_free_port(&self, _id: RemoteId, _preferred: u16) -> AppResult<u16> {
        Err(not_built())
    }
}
