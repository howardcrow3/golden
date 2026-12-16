//! Account visibility and private lines for couples sync. Visibility is about what the
//! partner's copy receives; it never changes totals on this computer.
use crate::ledger::AccountId;
use crate::{Db, DbError, Result};
use rusqlite::params;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visibility {
    /// Everything: balance, every line, notes and receipts.
    Shared,
    /// The account's name, kind and balance. No lines.
    Balance,
    /// Nothing at all.
    Private,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::Shared => "shared",
            Visibility::Balance => "balance",
            Visibility::Private => "private",
        }
    }

    pub fn parse(s: &str) -> Result<Visibility> {
        match s.trim().to_ascii_lowercase().as_str() {
            "shared" => Ok(Visibility::Shared),
            "balance" | "balance only" => Ok(Visibility::Balance),
            "private" => Ok(Visibility::Private),
            other => Err(DbError::Invalid(format!("unknown visibility {other:?}"))),
        }
    }
}

impl Db {
    pub fn set_account_visibility(&self, id: AccountId, v: Visibility) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE account SET visibility = ?2 WHERE id = ?1",
            params![id.0, v.as_str()],
        )?;
        if n == 0 {
            return Err(DbError::NotFound("No such account.".into()));
        }
        Ok(())
    }

    /// Every account's visibility, by local id.
    pub fn account_visibilities(&self) -> Result<HashMap<i64, Visibility>> {
        let mut st = self.conn.prepare("SELECT id, visibility FROM account")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, v) = r?;
            out.insert(id, Visibility::parse(&v)?);
        }
        Ok(out)
    }

    /// Keep one line's payee, memo, note and category from the partner (its amount still syncs).
    pub fn set_txn_private(&self, id: i64, private: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE txn SET private = ?2 WHERE id = ?1",
            params![id, private as i64],
        )?;
        if n == 0 {
            return Err(DbError::NotFound("No such transaction.".into()));
        }
        Ok(())
    }

    pub fn private_txn_ids(&self) -> Result<Vec<i64>> {
        let mut st = self
            .conn
            .prepare("SELECT id FROM txn WHERE private = 1 ORDER BY id")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
}
