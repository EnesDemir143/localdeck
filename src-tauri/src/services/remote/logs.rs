//! The end of the logs of a remote's projects, containers and units.

use super::access::Actor;
use crate::error::{AppError, AppResult};
use crate::models::{ControlTarget, RemoteId, ServiceLog};
use crate::services::runtime::Runtime;

impl Runtime {
    pub fn read_remote_log(
        &self,
        _actor: Actor,
        _id: RemoteId,
        _target: &ControlTarget,
        _lines: usize,
    ) -> AppResult<ServiceLog> {
        Err(AppError::Unsupported("Not built yet".into()))
    }
}
