//! Servers the user added: where they are, and nothing of what they said.

use super::database::Database;
use crate::error::AppResult;
use crate::models::{Remote, RemoteId};
use rusqlite::params;

impl Database {
    /// By name.
    pub fn list_remotes(&self) -> AppResult<Vec<Remote>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, target, name FROM remotes ORDER BY name COLLATE NOCASE, id")?;
        let remotes = stmt
            .query_map([], |row| {
                Ok(Remote {
                    id: row.get(0)?,
                    target: row.get(1)?,
                    name: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(remotes)
    }

    /// `None` when the target is there already.
    pub fn insert_remote(
        &mut self,
        target: &str,
        name: &str,
        now_ms: i64,
    ) -> AppResult<Option<Remote>> {
        let added = self.conn.execute(
            "INSERT OR IGNORE INTO remotes (target, name, created_at) VALUES (?1, ?2, ?3)",
            params![target, name, now_ms],
        )?;
        Ok((added > 0).then(|| Remote {
            id: self.conn.last_insert_rowid(),
            target: target.to_string(),
            name: name.to_string(),
        }))
    }

    /// Whether it was there.
    pub fn delete_remote(&mut self, id: RemoteId) -> AppResult<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM remotes WHERE id = ?1", [id])?
            > 0)
    }
}
