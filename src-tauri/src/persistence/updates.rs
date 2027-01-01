//! What LocalDeck remembers about its own updates. It shares the key/value table with the settings,
//! but none of it is for the user to set.

use super::database::Database;
use crate::error::{AppError, AppResult};
use rusqlite::{params, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

const KEY_CHECKED_AT: &str = "updateCheckedAt";
const KEY_SKIPPED: &str = "updateSkippedVersion";
const KEY_NOTIFIED: &str = "updateNotifiedVersion";
const KEY_RESTARTING: &str = "updateRestarting";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateMemory {
    /// Epoch milliseconds of the last check that got an answer.
    pub checked_at: Option<i64>,
    pub skipped_version: Option<String>,
    /// The last version the user got a notification about.
    pub notified_version: Option<String>,
    /// LocalDeck ended to start again as a new version, and hasn't started since.
    pub restarting: bool,
}

impl Database {
    pub fn load_update_memory(&self) -> AppResult<UpdateMemory> {
        Ok(UpdateMemory {
            checked_at: self.recall(KEY_CHECKED_AT)?,
            skipped_version: self.recall(KEY_SKIPPED)?,
            notified_version: self.recall(KEY_NOTIFIED)?,
            restarting: self.recall(KEY_RESTARTING)?,
        })
    }

    pub fn save_update_memory(&mut self, memory: &UpdateMemory) -> AppResult<()> {
        let entries = [
            (KEY_CHECKED_AT, encode(&memory.checked_at)?),
            (KEY_SKIPPED, encode(&memory.skipped_version)?),
            (KEY_NOTIFIED, encode(&memory.notified_version)?),
            (KEY_RESTARTING, encode(&memory.restarting)?),
        ];
        let tx = self.conn.transaction()?;
        for (key, value) in &entries {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// A missing or unreadable value counts as nothing remembered.
    fn recall<T: DeserializeOwned + Default>(&self, key: &str) -> AppResult<T> {
        let stored: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(stored
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default())
    }
}

fn encode<T: Serialize>(value: &T) -> AppResult<String> {
    serde_json::to_string(value)
        .map_err(|err| AppError::Database(format!("could not encode update state: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Settings;

    #[test]
    fn update_memory_and_settings_share_a_table_without_touching_each_other() {
        let mut db = Database::open_in_memory().unwrap();
        assert_eq!(db.load_update_memory().unwrap(), UpdateMemory::default());

        let settings = Settings {
            check_for_updates: false,
            ..Settings::default()
        };
        let memory = UpdateMemory {
            checked_at: Some(1_800_000_000_000),
            skipped_version: Some("0.4.1".into()),
            notified_version: Some("0.4.1".into()),
            restarting: true,
        };
        db.save_update_memory(&memory).unwrap();
        db.save_settings(&settings).unwrap();
        assert_eq!(db.load_update_memory().unwrap(), memory);
        assert_eq!(db.load_settings().unwrap(), settings);

        db.save_update_memory(&UpdateMemory::default()).unwrap();
        assert_eq!(db.load_update_memory().unwrap(), UpdateMemory::default());
        assert_eq!(db.load_settings().unwrap(), settings);
    }
}
