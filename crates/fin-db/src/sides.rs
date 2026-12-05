//! Personal and business sides. Every account has a side (Personal unless set), and a line
//! with no side of its own follows its account. A split part with no side follows its line.
//! The side is only a label: it never adds or removes a line, so Personal plus Business always
//! equals the whole household, and every matching and dedup rule works as before.
use crate::ledger::AccountId;
use crate::{Db, DbError, Result};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Personal,
    Business,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Personal => "personal",
            Side::Business => "business",
        }
    }

    pub fn parse(s: &str) -> Result<Side> {
        match s.trim().to_ascii_lowercase().as_str() {
            "personal" => Ok(Side::Personal),
            "business" => Ok(Side::Business),
            other => Err(DbError::Invalid(format!("unknown side {other:?}"))),
        }
    }
}

/// What put a line on its side, when it wasn't a hand move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SideBy {
    /// A merchant remembered on a side.
    Rule,
    /// Money back following the side of the purchase it returns.
    Refund,
}

impl SideBy {
    pub fn as_str(self) -> &'static str {
        match self {
            SideBy::Rule => "rule",
            SideBy::Refund => "refund",
        }
    }

    pub fn parse(s: &str) -> Result<SideBy> {
        match s {
            "rule" => Ok(SideBy::Rule),
            "refund" => Ok(SideBy::Refund),
            other => Err(DbError::Invalid(format!("unknown side source {other:?}"))),
        }
    }
}

/// The side of a line on the `txn` table aliased `t`.
pub(crate) const TXN_SIDE: &str =
    "coalesce(t.side, (SELECT a.side FROM account a WHERE a.id = t.account_id))";

/// The side of a split part on the `split` table aliased `s` whose line is aliased `t`.
pub(crate) const PART_SIDE: &str =
    "coalesce(s.side, t.side, (SELECT a.side FROM account a WHERE a.id = t.account_id))";

impl Db {
    /// Set the side every line of an account follows unless it has its own.
    pub fn set_account_side(&self, id: AccountId, side: Side) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE account SET side=?1 WHERE id=?2",
            params![side.as_str(), id.0],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("account {}", id.0)));
        }
        Ok(())
    }

    pub fn account_sides(&self) -> Result<HashMap<i64, Side>> {
        let mut st = self.conn.prepare("SELECT id, side FROM account")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, s) = r?;
            out.insert(id, Side::parse(&s)?);
        }
        Ok(out)
    }

    /// Put one line on a side by hand (`None` = follow its account again).
    pub fn set_txn_side(&self, id: i64, side: Option<Side>) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE txn SET side=?1, side_by=NULL WHERE id=?2",
            params![side.map(Side::as_str), id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Put one line on a side for a reason other than a hand move (`by` is
    /// [`SideBy::Rule`] or [`SideBy::Refund`]); `None` makes it follow its account again.
    pub fn set_txn_side_by(&self, id: i64, side: Option<Side>, by: SideBy) -> Result<()> {
        let by = side.map(|_| by.as_str());
        let n = self.conn.execute(
            "UPDATE txn SET side=?1, side_by=?2 WHERE id=?3",
            params![side.map(Side::as_str), by, id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// The side a line counts on: its own, else its account's.
    pub fn txn_side(&self, id: i64) -> Result<Side> {
        let s: Option<String> = self
            .conn
            .query_row(
                &format!("SELECT {TXN_SIDE} FROM txn t WHERE t.id=?1"),
                [id],
                |r| r.get(0),
            )
            .optional()?;
        match s {
            Some(s) => Side::parse(&s),
            None => Err(DbError::NotFound(format!("transaction {id}"))),
        }
    }

    /// Lines with a side of their own that was not set by hand, and what set it.
    pub fn txn_side_by(&self) -> Result<HashMap<i64, SideBy>> {
        let mut st = self.conn.prepare(
            "SELECT id, side_by FROM txn WHERE side IS NOT NULL AND side_by IS NOT NULL",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, s) = r?;
            out.insert(id, SideBy::parse(&s)?);
        }
        Ok(out)
    }

    /// Lines with a side of their own (set by hand, by a remembered merchant, or following
    /// a purchase they refund; see [`Db::txn_side_by`]).
    pub fn txn_sides(&self) -> Result<HashMap<i64, Side>> {
        let mut st = self
            .conn
            .prepare("SELECT id, side FROM txn WHERE side IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, s) = r?;
            out.insert(id, Side::parse(&s)?);
        }
        Ok(out)
    }
}
