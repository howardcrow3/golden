use crate::{Db, Result};
use rusqlite::{params, OptionalExtension};

impl Db {
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM setting WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO setting(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Delete every account, transaction, person and setting except the settings named in `keep`
    /// (the trial start and licence, so erasing data can't reset the trial). Categories are kept:
    /// they are names, not personal data.
    pub fn erase_personal_data(&self, keep: &[&str]) -> Result<()> {
        // All or nothing: a failure part-way must not leave half the data erased.
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "DELETE FROM txn; DELETE FROM txn_trash; DELETE FROM txn_history; DELETE FROM bank_account; DELETE FROM account; DELETE FROM person; DELETE FROM document; DELETE FROM ai_call;",
        )?;
        let mut stmt = tx.prepare("SELECT key FROM setting")?;
        let keys: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, rusqlite::Error>>()?;
        drop(stmt);
        for k in keys.iter().filter(|k| !keep.contains(&k.as_str())) {
            tx.execute("DELETE FROM setting WHERE key=?1", params![k])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Every setting whose key starts with `prefix`, sorted by key.
    pub fn settings_with_prefix(&self, prefix: &str) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT key, value FROM setting WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key",
        )?;
        let rows = stmt
            .query_map([prefix], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, rusqlite::Error>>()?;
        Ok(rows)
    }

    /// Change a setting only if it still holds `expected`. True when it was changed. Lets two
    /// programs sharing the database (the app and `golden --mcp`) never undo each other's write.
    pub fn replace_setting_if(&self, key: &str, expected: &str, value: &str) -> Result<bool> {
        Ok(self.conn.execute(
            "UPDATE setting SET value=?3 WHERE key=?1 AND value=?2",
            params![key, expected, value],
        )? == 1)
    }

    pub fn delete_setting(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM setting WHERE key=?1", params![key])?;
        Ok(())
    }

    /// Set only if missing; returns the stored value either way.
    pub fn set_setting_if_absent(&self, key: &str, value: &str) -> Result<String> {
        self.conn.execute(
            "INSERT OR IGNORE INTO setting(key,value) VALUES (?1,?2)",
            params![key, value],
        )?;
        Ok(self.get_setting(key)?.unwrap_or_else(|| value.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_listing_compare_and_set_and_delete() {
        let db = Db::open_in_memory().unwrap();
        db.set_setting("p:2", "b").unwrap();
        db.set_setting("p:1", "a").unwrap();
        db.set_setting("px", "no").unwrap();
        db.set_setting("q:1", "no").unwrap();
        let got = db.settings_with_prefix("p:").unwrap();
        assert_eq!(
            got,
            vec![("p:1".into(), "a".into()), ("p:2".into(), "b".into())]
        );
        // A prefix with LIKE wildcards is taken literally.
        db.set_setting("a_b", "x").unwrap();
        db.set_setting("acb", "y").unwrap();
        assert_eq!(db.settings_with_prefix("a_").unwrap().len(), 1);
        assert!(db.replace_setting_if("p:1", "a", "A").unwrap());
        assert!(!db.replace_setting_if("p:1", "a", "Z").unwrap());
        assert_eq!(db.get_setting("p:1").unwrap().as_deref(), Some("A"));
        assert!(!db.replace_setting_if("missing", "", "x").unwrap());
        db.delete_setting("p:1").unwrap();
        assert_eq!(db.get_setting("p:1").unwrap(), None);
    }

    #[test]
    fn settings_round_trip_and_overwrite() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_setting("a").unwrap(), None);
        db.set_setting("a", "1").unwrap();
        db.set_setting("a", "2").unwrap();
        assert_eq!(db.get_setting("a").unwrap().as_deref(), Some("2"));
    }

    #[test]
    fn if_absent_keeps_the_first_value() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            db.set_setting_if_absent("first", "2026-11-01").unwrap(),
            "2026-11-01"
        );
        assert_eq!(
            db.set_setting_if_absent("first", "2027-01-01").unwrap(),
            "2026-11-01"
        );
    }
}
