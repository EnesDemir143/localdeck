//! Addresses on the user's own domain that LocalDeck made, and how each was shared last. What is
//! needed to run their tunnels stays in `cloudflared`'s own files.

use super::database::Database;
use crate::error::AppResult;
use rusqlite::{params, OptionalExtension, Row};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainShare {
    pub host_name: String,
    /// UUID.
    pub tunnel_id: String,
    /// Share it only while Cloudflare Access protects it.
    pub protected: bool,
    /// `None` until it has been shared.
    pub local_port: Option<u16>,
    pub local_host_header: bool,
}

const COLUMNS: &str = "host_name, tunnel_id, protected, local_port, local_host_header";

fn domain_share(row: &Row) -> rusqlite::Result<DomainShare> {
    Ok(DomainShare {
        host_name: row.get(0)?,
        tunnel_id: row.get(1)?,
        protected: row.get(2)?,
        local_port: row.get(3)?,
        local_host_header: row.get(4)?,
    })
}

impl Database {
    pub fn list_domain_shares(&self) -> AppResult<Vec<DomainShare>> {
        let sql = format!("SELECT {COLUMNS} FROM domain_shares ORDER BY host_name");
        let mut stmt = self.conn.prepare(&sql)?;
        let shares = stmt
            .query_map([], domain_share)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(shares)
    }

    pub fn domain_share(&self, host_name: &str) -> AppResult<Option<DomainShare>> {
        let sql = format!("SELECT {COLUMNS} FROM domain_shares WHERE host_name = ?1");
        Ok(self
            .conn
            .query_row(&sql, [host_name], domain_share)
            .optional()?)
    }

    /// Remembers which tunnel the address leads to. How it was shared before stays.
    pub fn add_domain_share(
        &mut self,
        host_name: &str,
        tunnel_id: &str,
        now_ms: i64,
    ) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO domain_shares (host_name, tunnel_id, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(host_name) DO UPDATE SET tunnel_id = excluded.tunnel_id",
            params![host_name, tunnel_id, now_ms],
        )?;
        Ok(())
    }

    /// Remembers how it is shared, to do it again.
    pub fn update_domain_share(&mut self, share: &DomainShare) -> AppResult<()> {
        self.conn.execute(
            "UPDATE domain_shares SET protected = ?2, local_port = ?3, local_host_header = ?4
             WHERE host_name = ?1",
            params![
                share.host_name,
                share.protected,
                share.local_port,
                share.local_host_header
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_an_address_up_again_keeps_how_it_was_shared() {
        let mut db = Database::open_in_memory().unwrap();
        db.add_domain_share("app.example.com", "t1", 1).unwrap();
        let mut share = db.domain_share("app.example.com").unwrap().unwrap();
        assert!(share.protected, "unless the user decides otherwise");
        assert_eq!(share.local_port, None);

        share.local_port = Some(3000);
        share.local_host_header = true;
        db.update_domain_share(&share).unwrap();
        db.add_domain_share("app.example.com", "t2", 2).unwrap();
        share.tunnel_id = "t2".into();
        assert_eq!(db.list_domain_shares().unwrap(), [share]);
        assert_eq!(db.domain_share("other.example.com").unwrap(), None);
    }
}
