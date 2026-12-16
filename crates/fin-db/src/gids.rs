//! Household-wide ids (gids) for rows that couples sync shares. Local integer ids stay as the
//! keys every query uses; a gid names the same row on every computer in the household.
use crate::{Db, DbError, Result};
use rusqlite::OptionalExtension;

/// Tables whose rows carry a gid.
pub const SYNCED_TABLES: [&str; 4] = ["account", "txn", "split", "document"];

fn table(name: &str) -> Result<&'static str> {
    SYNCED_TABLES
        .iter()
        .find(|t| **t == name)
        .copied()
        .ok_or_else(|| DbError::Invalid(format!("{name} has no household ids")))
}

impl Db {
    /// The gid of a row, by its local id.
    pub fn gid_of(&self, table_name: &str, id: i64) -> Result<Option<String>> {
        let t = table(table_name)?;
        Ok(self
            .conn
            .query_row(&format!("SELECT gid FROM {t} WHERE id = ?1"), [id], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten())
    }

    /// The local id of a row, by its gid.
    pub fn id_of_gid(&self, table_name: &str, gid: &str) -> Result<Option<i64>> {
        let t = table(table_name)?;
        Ok(self
            .conn
            .query_row(&format!("SELECT id FROM {t} WHERE gid = ?1"), [gid], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Rows in a synced table that have no gid (should always be none).
    pub fn rows_without_gid(&self, table_name: &str) -> Result<i64> {
        let t = table(table_name)?;
        Ok(self.conn.query_row(
            &format!("SELECT count(*) FROM {t} WHERE gid IS NULL"),
            [],
            |r| r.get(0),
        )?)
    }
}
