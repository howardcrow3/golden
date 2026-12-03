//! Whose money: mine, yours or ours. Every account has an owner (joint unless set), a line
//! with no owner of its own follows its account, and a split part with none follows its line.
//! An owner is a household person's id or joint. Like sides, the owner is only a label: it never
//! adds or removes a line, so the owners' shares always add up to the whole household.
use crate::ledger::AccountId;
use crate::{Db, DbError, Result};
use rusqlite::params;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    /// Shared money ("ours").
    Joint,
    /// One person's money, by their household person id.
    Person(String),
}

impl Owner {
    pub fn as_str(&self) -> &str {
        match self {
            Owner::Joint => "joint",
            Owner::Person(id) => id,
        }
    }

    /// "joint" (any case) or a person id: letters, digits, `-` and `_`, at most 64.
    pub fn parse(s: &str) -> Result<Owner> {
        let t = s.trim();
        if t.eq_ignore_ascii_case("joint") {
            return Ok(Owner::Joint);
        }
        let ok = !t.is_empty()
            && t.len() <= 64
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if ok {
            Ok(Owner::Person(t.to_string()))
        } else {
            Err(DbError::Invalid(format!("unknown owner {s:?}")))
        }
    }

    fn from_column(s: Option<String>) -> Result<Option<Owner>> {
        s.map(|s| Owner::parse(&s)).transpose()
    }
}

impl Db {
    /// Set who owns an account. Joint is stored as no owner.
    pub fn set_account_owner(&self, id: AccountId, owner: &Owner) -> Result<()> {
        let value = match owner {
            Owner::Joint => None,
            Owner::Person(p) => Some(p.as_str()),
        };
        let n = self.conn.execute(
            "UPDATE account SET owner=?1 WHERE id=?2",
            params![value, id.0],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("account {}", id.0)));
        }
        Ok(())
    }

    /// Every account's owner (joint when none is set).
    pub fn account_owners(&self) -> Result<HashMap<i64, Owner>> {
        let mut st = self.conn.prepare("SELECT id, owner FROM account")?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, o) = r?;
            out.insert(id, Owner::from_column(o)?.unwrap_or(Owner::Joint));
        }
        Ok(out)
    }

    /// Give one line its own owner (`None` = follow its account again).
    pub fn set_txn_owner(&self, id: i64, owner: Option<&Owner>) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE txn SET owner=?1 WHERE id=?2",
            params![owner.map(Owner::as_str), id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Lines whose owner was set by hand.
    pub fn txn_owners(&self) -> Result<HashMap<i64, Owner>> {
        let mut st = self
            .conn
            .prepare("SELECT id, owner FROM txn WHERE owner IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for r in rows {
            let (id, o) = r?;
            out.insert(id, Owner::parse(&o)?);
        }
        Ok(out)
    }

    /// Give each part of a line's split its own owner, in the order the parts were saved
    /// (`None` = follow the line). Saving the split again clears them.
    pub fn set_split_owners(&self, txn_id: i64, owners: &[Option<Owner>]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let ids: Vec<i64> = {
            let mut st = tx.prepare("SELECT id FROM split WHERE txn_id=?1 ORDER BY id")?;
            let rows = st.query_map([txn_id], |r| r.get(0))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        if ids.len() != owners.len() {
            return Err(DbError::Invalid(format!(
                "transaction {txn_id} has {} split parts, not {}",
                ids.len(),
                owners.len()
            )));
        }
        for (id, o) in ids.iter().zip(owners) {
            tx.execute(
                "UPDATE split SET owner=?1 WHERE id=?2",
                params![o.as_ref().map(Owner::as_str), id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Each split line's part owners, in the order the parts were saved (same order as
    /// `all_sided_splits`). Lines whose parts have no owners of their own are left out.
    pub fn split_owners(&self) -> Result<HashMap<i64, Vec<Option<Owner>>>> {
        let mut st = self.conn.prepare(
            "SELECT txn_id, owner FROM split WHERE txn_id IN (SELECT txn_id FROM split WHERE owner IS NOT NULL) ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut out: HashMap<i64, Vec<Option<Owner>>> = HashMap::new();
        for r in rows {
            let (id, o) = r?;
            out.entry(id).or_default().push(Owner::from_column(o)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owners_parse_and_print() {
        assert_eq!(Owner::parse("Joint").unwrap(), Owner::Joint);
        assert_eq!(
            Owner::parse(" a1b2-c_3 ").unwrap(),
            Owner::Person("a1b2-c_3".into())
        );
        assert_eq!(Owner::Person("x".into()).as_str(), "x");
        assert_eq!(Owner::Joint.as_str(), "joint");
        assert!(Owner::parse("").is_err());
        assert!(Owner::parse("a b").is_err());
        assert!(Owner::parse("'; DROP").is_err());
        assert!(Owner::parse(&"x".repeat(65)).is_err());
    }
}
