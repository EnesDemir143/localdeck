//! Projects of a remote that were seen there, and what the user decided about them. They are listed
//! while nothing of them runs, so that they can be started again.

use super::database::Database;
use crate::error::{AppError, AppResult};
use crate::models::{LaunchProfile, PrimaryCommand, RemoteId};
use rusqlite::params;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// Per remote; those not seen for longest are forgotten first, favourites never.
const MAX_PROJECTS: usize = 200;

/// What LocalDeck last started for a project; repeated by a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LastStart {
    pub profile_id: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RememberedProject {
    /// `RemoteProject::id`.
    pub id: String,
    /// The detected name.
    pub name: String,
    pub root_path: Option<String>,
    pub display_name: Option<String>,
    pub favorite: bool,
    pub primary_command: Option<PrimaryCommand>,
    pub launch_profiles: Vec<LaunchProfile>,
    pub last_start: Option<LastStart>,
    pub last_seen_at: i64,
}

/// What can't be read counts as never stored.
fn decode<T: DeserializeOwned>(json: Option<String>) -> Option<T> {
    serde_json::from_str(&json?).ok()
}

fn encode<T: Serialize>(value: &T) -> AppResult<String> {
    serde_json::to_string(value)
        .map_err(|err| AppError::Database(format!("could not encode a project: {err}")))
}

impl Database {
    pub fn list_remote_projects(&self, remote: RemoteId) -> AppResult<Vec<RememberedProject>> {
        let mut stmt = self.conn.prepare(
            "SELECT project_id, name, root_path, display_name, favorite, primary_command,
                    launch_profiles, last_start, last_seen_at
             FROM remote_projects WHERE remote_id = ?1 ORDER BY project_id",
        )?;
        let projects = stmt
            .query_map([remote], |row| {
                Ok(RememberedProject {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    root_path: row.get(2)?,
                    display_name: row.get(3)?,
                    favorite: row.get(4)?,
                    primary_command: decode(row.get(5)?),
                    launch_profiles: decode(row.get(6)?).unwrap_or_default(),
                    last_start: decode(row.get(7)?),
                    last_seen_at: row.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(projects)
    }

    /// Remembers what runs now: id, detected name and folder of each.
    pub fn touch_remote_projects(
        &mut self,
        remote: RemoteId,
        seen: &[(&str, &str, Option<&str>)],
        now_ms: i64,
    ) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        for (id, name, root) in seen {
            tx.execute(
                "INSERT INTO remote_projects (remote_id, project_id, name, root_path, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(remote_id, project_id) DO UPDATE SET
                    name = excluded.name, root_path = excluded.root_path,
                    last_seen_at = excluded.last_seen_at",
                params![remote, id, name, root, now_ms],
            )?;
        }
        tx.execute(
            "DELETE FROM remote_projects WHERE remote_id = ?1 AND favorite = 0 AND project_id NOT IN (
                SELECT project_id FROM remote_projects WHERE remote_id = ?1
                ORDER BY favorite DESC, last_seen_at DESC LIMIT ?2)",
            params![remote, MAX_PROJECTS as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_remote_project_name(
        &mut self,
        remote: RemoteId,
        project: &str,
        name: Option<&str>,
    ) -> AppResult<()> {
        self.update_remote_project(remote, project, "display_name", &name)
    }

    pub fn set_remote_project_favorite(
        &mut self,
        remote: RemoteId,
        project: &str,
        favorite: bool,
    ) -> AppResult<()> {
        self.update_remote_project(remote, project, "favorite", &favorite)
    }

    pub fn set_remote_primary_command(
        &mut self,
        remote: RemoteId,
        project: &str,
        command: Option<&PrimaryCommand>,
    ) -> AppResult<()> {
        let json = command.map(encode).transpose()?;
        self.update_remote_project(remote, project, "primary_command", &json)
    }

    pub fn set_remote_launch_profiles(
        &mut self,
        remote: RemoteId,
        project: &str,
        profiles: &[LaunchProfile],
    ) -> AppResult<()> {
        let json = encode(&profiles)?;
        self.update_remote_project(remote, project, "launch_profiles", &json)
    }

    pub fn set_remote_last_start(
        &mut self,
        remote: RemoteId,
        project: &str,
        start: &LastStart,
    ) -> AppResult<()> {
        let json = encode(start)?;
        self.update_remote_project(remote, project, "last_start", &json)
    }

    /// Whether it was there.
    pub fn forget_remote_project(&mut self, remote: RemoteId, project: &str) -> AppResult<bool> {
        let sql = "DELETE FROM remote_projects WHERE remote_id = ?1 AND project_id = ?2";
        Ok(self.conn.execute(sql, params![remote, project])? > 0)
    }

    /// `column` is one of the names above, never input.
    fn update_remote_project(
        &mut self,
        remote: RemoteId,
        project: &str,
        column: &'static str,
        value: &dyn rusqlite::ToSql,
    ) -> AppResult<()> {
        let sql = format!(
            "UPDATE remote_projects SET {column} = ?3 WHERE remote_id = ?1 AND project_id = ?2"
        );
        match self.conn.execute(&sql, params![remote, project, value])? {
            0 => Err(AppError::InvalidInput(
                "LocalDeck doesn't know this project any more".into(),
            )),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_decided_survives_seeing_the_project_again_and_goes_with_the_remote() {
        let mut db = Database::open_in_memory().unwrap();
        let box_ = db.insert_remote("a", "a", "m", 1).unwrap().unwrap().id;
        let other = db.insert_remote("b", "b", "n", 1).unwrap().unwrap().id;
        let web = ("dir:/srv/web", "web", Some("/srv/web"));
        db.touch_remote_projects(box_, &[web], 5).unwrap();
        db.set_remote_project_name(box_, web.0, Some("Shop"))
            .unwrap();
        db.set_remote_project_favorite(box_, web.0, true).unwrap();
        let start = LastStart {
            profile_id: None,
            port: Some(3001),
        };
        db.set_remote_last_start(box_, web.0, &start).unwrap();
        db.touch_remote_projects(box_, &[(web.0, "web2", web.2)], 9)
            .unwrap();

        let known = db.list_remote_projects(box_).unwrap();
        assert_eq!(known.len(), 1);
        assert_eq!(known[0].name, "web2");
        assert_eq!(known[0].display_name.as_deref(), Some("Shop"));
        assert_eq!((known[0].favorite, known[0].last_seen_at), (true, 9));
        assert_eq!(known[0].last_start.as_ref(), Some(&start));
        assert!(db.list_remote_projects(other).unwrap().is_empty());
        assert!(db.set_remote_project_favorite(other, web.0, true).is_err());

        db.delete_remote(box_).unwrap();
        assert!(db.list_remote_projects(box_).unwrap().is_empty());
    }

    #[test]
    fn only_so_many_are_remembered_and_favourites_always() {
        let mut db = Database::open_in_memory().unwrap();
        let id = db.insert_remote("a", "a", "m", 1).unwrap().unwrap().id;
        db.touch_remote_projects(id, &[("first", "x", None)], 0)
            .unwrap();
        db.set_remote_project_favorite(id, "first", true).unwrap();
        for at in 1..=(MAX_PROJECTS as i64 + 5) {
            let name = format!("p{at:04}");
            db.touch_remote_projects(id, &[(&name, "x", None)], at)
                .unwrap();
        }
        let known = db.list_remote_projects(id).unwrap();
        assert_eq!(known.len(), MAX_PROJECTS);
        assert!(known.iter().any(|p| p.id == "first"));
        assert!(!known.iter().any(|p| p.id == "p0001"));
    }
}
