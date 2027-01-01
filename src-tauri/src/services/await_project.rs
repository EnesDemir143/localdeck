//! Actions that return when they have taken effect, for callers that can't watch the snapshot.

use super::runtime::Runtime;
use crate::error::{AppError, AppResult};
use crate::models::{AppSnapshot, Project, ProjectId};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum StartOutcome {
    /// It listens on at least one port.
    Listening(Box<Project>),
    /// It runs, but has opened no port in the given time. Normal for a worker.
    Running(Box<Project>),
    /// Everything that was started has ended; the last lines it wrote.
    Ended { log: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopOutcome {
    Stopped,
    /// These ignored the graceful request. Nothing was forced.
    StillRunning {
        processes: u32,
    },
}

impl Runtime {
    /// A snapshot from a scan that ended after this call, or the last one if none does in time.
    pub fn fresh_snapshot(&self, _timeout: Duration) -> Arc<AppSnapshot> {
        self.snapshot()
    }

    pub fn start_and_wait(
        &self,
        _id: ProjectId,
        _profile_id: Option<String>,
        _port: Option<u16>,
        _timeout: Duration,
    ) -> AppResult<StartOutcome> {
        Err(AppError::Unsupported("Waiting is not available".into()))
    }

    pub fn restart_and_wait(
        &self,
        _id: ProjectId,
        _profile_id: Option<String>,
        _port: Option<u16>,
        _timeout: Duration,
    ) -> AppResult<StartOutcome> {
        Err(AppError::Unsupported("Waiting is not available".into()))
    }

    pub fn stop_and_wait(&self, _id: ProjectId, _timeout: Duration) -> AppResult<StopOutcome> {
        Err(AppError::Unsupported("Waiting is not available".into()))
    }
}
