//! What LocalDeck did on a remote. It goes with the remote.

use super::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{RemoteActivityEvent, RemoteId};
use rusqlite::params;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

/// Per remote; the oldest go first.
const MAX_EVENTS: usize = 500;

/// The name a kind or result has in the interface.
fn encode<T: Serialize>(value: T) -> AppResult<String> {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => Ok(name),
        other => Err(AppError::Database(format!(
            "could not encode remote activity: {other:?}"
        ))),
    }
}

fn decode<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(Value::String(name.into())).ok()
}

impl Database {
    /// The event gets a new id, whatever `event` says.
    pub fn insert_remote_activity(
        &mut self,
        remote: RemoteId,
        event: &RemoteActivityEvent,
    ) -> AppResult<()> {
        let (kind, result) = (encode(event.kind)?, encode(event.result)?);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO remote_activity
                (remote_id, kind, target, project_id, result, detail, by_agent, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                remote,
                kind,
                event.target,
                event.project_id,
                result,
                event.detail,
                event.by_agent,
                event.created_at
            ],
        )?;
        tx.execute(
            "DELETE FROM remote_activity WHERE remote_id = ?1 AND id NOT IN (
                SELECT id FROM remote_activity WHERE remote_id = ?1 ORDER BY id DESC LIMIT ?2)",
            params![remote, MAX_EVENTS as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Newest first. What another version of LocalDeck stored and this one doesn't know is left out.
    pub fn list_remote_activity(&self, remote: RemoteId) -> AppResult<Vec<RemoteActivityEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, target, project_id, result, detail, by_agent, created_at
             FROM remote_activity WHERE remote_id = ?1 ORDER BY id DESC",
        )?;
        let events = stmt.query_map([remote], |row| {
            let (kind, result): (String, String) = (row.get(1)?, row.get(4)?);
            let Some((kind, result)) = decode(&kind).zip(decode(&result)) else {
                return Ok(None);
            };
            Ok(Some(RemoteActivityEvent {
                id: row.get(0)?,
                kind,
                target: row.get(2)?,
                project_id: row.get(3)?,
                result,
                detail: row.get(5)?,
                by_agent: row.get(6)?,
                created_at: row.get(7)?,
            }))
        })?;
        let events = events.filter_map(Result::transpose);
        Ok(events.collect::<rusqlite::Result<_>>()?)
    }

    pub fn clear_remote_activity(&mut self, remote: RemoteId) -> AppResult<()> {
        let sql = "DELETE FROM remote_activity WHERE remote_id = ?1";
        self.conn.execute(sql, [remote])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ActionResult, RemoteActivityKind};

    fn event(at: i64) -> RemoteActivityEvent {
        RemoteActivityEvent {
            id: 0,
            kind: RemoteActivityKind::ForceStopped,
            target: "web".into(),
            project_id: Some("dir:/srv/web".into()),
            result: ActionResult::Unconfirmed,
            detail: Some("The connection was lost.".into()),
            by_agent: true,
            created_at: at,
        }
    }

    #[test]
    fn a_remote_keeps_its_newest_events_and_takes_them_with_it() {
        let mut db = Database::open_in_memory().unwrap();
        let busy = db.insert_remote("a", "a", "m", 1).unwrap().unwrap().id;
        let quiet = db.insert_remote("b", "b", "n", 1).unwrap().unwrap().id;
        db.insert_remote_activity(quiet, &event(1)).unwrap();
        for at in 1..=(MAX_EVENTS as i64 + 3) {
            db.insert_remote_activity(busy, &event(at)).unwrap();
        }
        let events = db.list_remote_activity(busy).unwrap();
        assert_eq!(events.len(), MAX_EVENTS);
        let newest = RemoteActivityEvent {
            id: events[0].id,
            ..event(MAX_EVENTS as i64 + 3)
        };
        assert_eq!(events[0], newest);
        assert_eq!(events.last().unwrap().created_at, 4);
        assert_eq!(db.list_remote_activity(quiet).unwrap().len(), 1);

        db.delete_remote(busy).unwrap();
        assert!(db.list_remote_activity(busy).unwrap().is_empty());
        assert!(db.insert_remote_activity(busy, &event(1)).is_err());
        db.clear_remote_activity(quiet).unwrap();
        assert!(db.list_remote_activity(quiet).unwrap().is_empty());
    }

    #[test]
    fn events_of_a_newer_version_are_left_out() {
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert_remote("a", "a", "m", 1).unwrap().unwrap().id;
        for at in 1..=3 {
            db.insert_remote_activity(id, &event(at)).unwrap();
        }
        db.execute_for_tests(
            "UPDATE remote_activity SET kind = 'teleported' WHERE created_at = 1;
             UPDATE remote_activity SET result = 'maybe' WHERE created_at = 3;",
        )
        .unwrap();
        let events = db.list_remote_activity(id).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].created_at, 2);
    }
}
