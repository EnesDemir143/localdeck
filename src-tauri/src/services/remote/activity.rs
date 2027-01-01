//! What LocalDeck did on a remote. Bounded like the activity of this machine.

use super::access::Actor;
use super::probe::clean;
use crate::error::AppResult;
use crate::models::{ActionResult, RemoteActivityEvent, RemoteActivityKind, RemoteId};
use crate::services::runtime::{lock, unix_ms, Runtime};
use crate::services::tunnels::log::{plain_text, redact};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRemoteActivity {
    pub actor: Actor,
    pub kind: RemoteActivityKind,
    pub target: String,
    pub project_id: Option<String>,
    pub result: ActionResult,
    pub detail: Option<String>,
}

/// Names and reasons may come from the server.
fn shown(text: &str) -> String {
    clean(&redact(&plain_text(text)))
}

impl Runtime {
    /// Never fails the action it is about: what can't be stored is only logged.
    // Until the actions that use it are there.
    #[allow(dead_code)]
    pub(crate) fn record_remote_activity(&self, id: RemoteId, activity: NewRemoteActivity) {
        let event = RemoteActivityEvent {
            id: 0,
            kind: activity.kind,
            target: shown(&activity.target),
            project_id: activity.project_id,
            result: activity.result,
            detail: activity
                .detail
                .map(|detail| shown(&detail))
                .filter(|detail| !detail.is_empty()),
            by_agent: activity.actor == Actor::Agent,
            created_at: unix_ms(),
        };
        if let Err(err) = lock(&self.db).insert_remote_activity(id, &event) {
            tracing::warn!(remote = id, %err, "could not store what was done on a remote");
        }
    }

    /// Newest first.
    pub fn list_remote_activity(&self, id: RemoteId) -> AppResult<Vec<RemoteActivityEvent>> {
        self.remote(id)?;
        lock(&self.db).list_remote_activity(id)
    }

    pub fn clear_remote_activity(&self, id: RemoteId) -> AppResult<()> {
        self.remote(id)?;
        lock(&self.db).clear_remote_activity(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project_detector::DetectorConfig;
    use crate::engine::Engine;
    use crate::persistence::Database;

    #[test]
    fn what_is_recorded_is_bounded_and_clean_and_never_fails_its_caller() {
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert_remote("box", "box", "m", 1).unwrap().unwrap().id;
        let runtime = Runtime::new(db, Engine::new(DetectorConfig::default())).unwrap();
        let activity = NewRemoteActivity {
            actor: Actor::Agent,
            kind: RemoteActivityKind::Started,
            target: "we\u{1}b\n".repeat(1_000),
            project_id: None,
            result: ActionResult::Failed,
            detail: Some("refused\0 password=hunter2".into()),
        };
        runtime.record_remote_activity(99, activity.clone());
        runtime.record_remote_activity(id, activity);
        let events = runtime.list_remote_activity(id).unwrap();
        assert_eq!(events.len(), 1);
        assert!(events[0].target.starts_with("webweb") && events[0].target.len() <= 300);
        let detail = events[0].detail.as_deref();
        assert_eq!(detail, Some("refused password=[redacted]"));
        assert!(events[0].by_agent);
    }
}
