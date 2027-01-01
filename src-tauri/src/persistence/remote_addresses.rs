//! Addresses LocalDeck published with Tailscale on a remote. They stay there when LocalDeck ends, and
//! only what is recorded here is taken back.

use super::database::Database;
use crate::error::AppResult;
use crate::models::RemoteId;
use rusqlite::params;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnAddress {
    pub remote_id: RemoteId,
    /// The machine it was published on.
    pub identity: String,
    pub https_port: u16,
    pub mount: String,
    /// Where it led, such as `http://127.0.0.1:3000`.
    pub service: String,
    /// With Funnel.
    pub public: bool,
    pub created_at: i64,
}

impl Database {
    pub fn own_addresses(&self, remote: RemoteId) -> AppResult<Vec<OwnAddress>> {
        let mut stmt = self.conn.prepare(
            "SELECT identity, https_port, mount, service, public, created_at
             FROM remote_addresses WHERE remote_id = ?1 ORDER BY https_port, mount",
        )?;
        let addresses = stmt
            .query_map([remote], |row| {
                Ok(OwnAddress {
                    remote_id: remote,
                    identity: row.get(0)?,
                    https_port: row.get(1)?,
                    mount: row.get(2)?,
                    service: row.get(3)?,
                    public: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(addresses)
    }

    /// Replaces what was known about the same port and path.
    pub fn keep_address(&mut self, address: &OwnAddress) -> AppResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO remote_addresses
             (remote_id, identity, https_port, mount, service, public, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                address.remote_id,
                address.identity,
                address.https_port,
                address.mount,
                address.service,
                address.public,
                address.created_at
            ],
        )?;
        Ok(())
    }

    pub fn forget_address(&mut self, address: &OwnAddress) -> AppResult<()> {
        self.conn.execute(
            "DELETE FROM remote_addresses
             WHERE remote_id = ?1 AND https_port = ?2 AND mount = ?3",
            params![address.remote_id, address.https_port, address.mount],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_belongs_to_one_port_and_path_and_goes_with_its_remote() {
        let mut db = Database::open_in_memory().unwrap();
        let mut add = |target| {
            let remote = db.insert_remote(target, target, "m", 1).unwrap();
            remote.unwrap().id
        };
        let (here, other) = (add("a"), add("b"));
        let address = |remote_id, https_port, service: &str| OwnAddress {
            remote_id,
            identity: "m".into(),
            https_port,
            mount: "/".into(),
            service: service.into(),
            public: true,
            created_at: 5,
        };
        for address in [
            address(here, 443, "old"),
            address(here, 443, "new"),
            address(here, 8443, "x"),
            address(other, 443, "y"),
        ] {
            db.keep_address(&address).unwrap();
        }
        let first = address(here, 443, "new");
        let second = address(here, 8443, "x");
        assert_eq!(
            db.own_addresses(here).unwrap(),
            [first.clone(), second.clone()]
        );
        db.forget_address(&first).unwrap();
        assert_eq!(db.own_addresses(here).unwrap(), [second]);
        assert_eq!(db.own_addresses(other).unwrap().len(), 1);
        db.delete_remote(here).unwrap();
        assert!(db.own_addresses(here).unwrap().is_empty());
    }
}
