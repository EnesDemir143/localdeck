//! Servers the user added: where they are and what the user decided about them. Nothing of what they
//! said, except which machine it was.

use super::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{Remote, RemoteAgentAccess, RemoteId};
use rusqlite::{params, OptionalExtension, Row};

const COLUMNS: &str = "id, target, name, alias, agent_access";

fn remote(row: &Row) -> rusqlite::Result<Remote> {
    let access: Option<String> = row.get(4)?;
    Ok(Remote {
        id: row.get(0)?,
        target: row.get(1)?,
        name: row.get(2)?,
        alias: row.get(3)?,
        // What can't be read allows nothing.
        agent_access: access
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default(),
    })
}

impl Database {
    /// In the user's order; those never moved come last, by name.
    pub fn list_remotes(&self) -> AppResult<Vec<Remote>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM remotes
             ORDER BY position IS NULL, position, COALESCE(alias, name) COLLATE NOCASE, id"
        ))?;
        let remotes = stmt
            .query_map([], remote)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(remotes)
    }

    /// `None` when the target is there already.
    pub fn insert_remote(
        &mut self,
        target: &str,
        name: &str,
        identity: &str,
        now_ms: i64,
    ) -> AppResult<Option<Remote>> {
        let added = self.conn.execute(
            "INSERT OR IGNORE INTO remotes (target, name, identity, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![target, name, identity, now_ms],
        )?;
        Ok((added > 0).then(|| Remote {
            id: self.conn.last_insert_rowid(),
            target: target.to_string(),
            name: name.to_string(),
            alias: None,
            agent_access: RemoteAgentAccess::default(),
        }))
    }

    /// Whether it was there.
    pub fn delete_remote(&mut self, id: RemoteId) -> AppResult<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM remotes WHERE id = ?1", [id])?
            > 0)
    }

    pub fn set_remote_alias(&mut self, id: RemoteId, alias: Option<&str>) -> AppResult<()> {
        self.update_remote(id, "alias", &alias)
    }

    pub fn set_remote_agent_access(
        &mut self,
        id: RemoteId,
        access: RemoteAgentAccess,
    ) -> AppResult<()> {
        let json = serde_json::to_string(&access)
            .map_err(|err| AppError::Database(format!("could not encode agent access: {err}")))?;
        self.update_remote(id, "agent_access", &json)
    }

    /// Which machine it is; `None` for one added before LocalDeck asked.
    pub fn remote_identity(&self, id: RemoteId) -> AppResult<Option<String>> {
        let identity = self
            .conn
            .query_row("SELECT identity FROM remotes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        identity.ok_or(AppError::RemoteNotFound { id })
    }

    pub fn set_remote_identity(&mut self, id: RemoteId, identity: &str) -> AppResult<()> {
        self.update_remote(id, "identity", &identity)
    }

    /// `ids` in the wanted order. Those left out keep their place behind them.
    pub fn order_remotes(&mut self, ids: &[RemoteId]) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("UPDATE remotes SET position = NULL", [])?;
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE remotes SET position = ?2 WHERE id = ?1",
                params![id, position as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// `column` is one of the names above, never input.
    fn update_remote(
        &mut self,
        id: RemoteId,
        column: &'static str,
        value: &dyn rusqlite::ToSql,
    ) -> AppResult<()> {
        let sql = format!("UPDATE remotes SET {column} = ?2 WHERE id = ?1");
        match self.conn.execute(&sql, params![id, value])? {
            0 => Err(AppError::RemoteNotFound { id }),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_user_decided_about_a_remote_is_kept() {
        let mut db = Database::open_in_memory().unwrap();
        let mut add = |target| {
            db.insert_remote(target, target, "m1", 1)
                .unwrap()
                .unwrap()
                .id
        };
        let (b, a, c) = (add("b"), add("a"), add("c"));
        let names = |db: &Database| -> Vec<String> {
            let remotes = db.list_remotes().unwrap();
            remotes
                .into_iter()
                .map(|r| r.alias.unwrap_or(r.name))
                .collect()
        };
        assert_eq!(names(&db), ["a", "b", "c"]);
        db.set_remote_alias(a, Some("z")).unwrap();
        assert_eq!(names(&db), ["b", "c", "z"]);
        db.order_remotes(&[c, a]).unwrap();
        assert_eq!(names(&db), ["c", "z", "b"]);

        let access = RemoteAgentAccess {
            read_logs: true,
            ..Default::default()
        };
        db.set_remote_agent_access(b, access).unwrap();
        let of = |db: &Database, id| {
            let remotes = db.list_remotes().unwrap();
            remotes.iter().find(|r| r.id == id).unwrap().agent_access
        };
        assert_eq!(of(&db, b), access);
        assert_eq!(of(&db, a), RemoteAgentAccess::default());
        db.conn
            .execute("UPDATE remotes SET agent_access = 'x'", [])
            .unwrap();
        assert_eq!(of(&db, b), RemoteAgentAccess::default());

        assert_eq!(db.remote_identity(b).unwrap().as_deref(), Some("m1"));
        db.set_remote_identity(b, "m2").unwrap();
        assert_eq!(db.remote_identity(b).unwrap().as_deref(), Some("m2"));
        for missing in [
            db.remote_identity(99).err(),
            db.set_remote_alias(99, None).err(),
        ] {
            assert!(matches!(missing, Some(AppError::RemoteNotFound { id: 99 })));
        }
    }
}
