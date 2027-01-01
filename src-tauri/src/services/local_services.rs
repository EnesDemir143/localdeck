//! The systemd units and containers of this machine. Linux only.

use crate::error::{AppError, AppResult};
use crate::models::{ActionOutcome, ControlAction, ControlTarget, LocalServices, ServiceLog};
use crate::services::runtime::Runtime;

fn not_built() -> AppError {
    AppError::Unsupported("Not built yet".into())
}

impl Runtime {
    pub fn local_services(&self) -> AppResult<LocalServices> {
        Err(not_built())
    }

    /// `target` is a container or a unit.
    pub fn control_local_service(
        &self,
        _target: &ControlTarget,
        _action: ControlAction,
    ) -> AppResult<ActionOutcome> {
        Err(not_built())
    }

    pub fn cancel_local_service_action(&self, _target: &ControlTarget) -> AppResult<()> {
        Err(not_built())
    }

    pub fn read_local_service_log(
        &self,
        _target: &ControlTarget,
        _lines: usize,
    ) -> AppResult<ServiceLog> {
        Err(not_built())
    }
}
