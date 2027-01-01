//! What LocalDeck did on a remote. Bounded like the activity of this machine.

use super::access::Actor;
use crate::error::AppResult;
use crate::models::{ActionResult, RemoteActivityEvent, RemoteActivityKind, RemoteId};
use crate::services::runtime::Runtime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRemoteActivity {
    pub actor: Actor,
    pub kind: RemoteActivityKind,
    pub target: String,
    pub project_id: Option<String>,
    pub result: ActionResult,
    pub detail: Option<String>,
}

impl Runtime {
    /// Never fails the action it is about: what can't be stored is only logged.
    #[allow(dead_code)]
    pub(crate) fn record_remote_activity(&self, _id: RemoteId, _activity: NewRemoteActivity) {}

    /// Newest first.
    pub fn list_remote_activity(&self, _id: RemoteId) -> AppResult<Vec<RemoteActivityEvent>> {
        Ok(Vec::new())
    }

    pub fn clear_remote_activity(&self, _id: RemoteId) -> AppResult<()> {
        Ok(())
    }
}
