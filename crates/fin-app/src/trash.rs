//! Delete a line, with Recently deleted and Restore for 30 days (TXN-10). The rows live in
//! `fin_db::trash`; this keeps refund pairs right: a purchase whose refund is deleted counts
//! again, and a restored line is paired afresh, so nothing is ever counted twice or dropped.
use crate::App;
use chrono::Duration;
use fin_db::dupes::same_payee;
use fin_db::trash::TrashedTxn;

/// How long a deleted line can be restored.
pub const KEEP_DAYS: i64 = 30;

impl App {
    fn purge_old_trash(&self) -> Result<(), String> {
        let cutoff = ((self.clock)() - Duration::days(KEEP_DAYS))
            .format("%Y-%m-%d")
            .to_string();
        self.db.purge_trash(&cutoff).map_err(|e| e.to_string())?;
        self.db.purge_orphan_history().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Move lines to Recently deleted. Returns how many were deleted.
    pub fn delete_transactions(&mut self, ids: &[i64]) -> Result<usize, String> {
        self.require_edit()?;
        for &id in ids {
            let t = self.db.get_txn(id).map_err(|e| e.to_string())?;
            self.ensure_open(t.day)?;
        }
        let netted: std::collections::HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        // The other half of each refund pair being deleted: it counts again on its own.
        let mut partners = vec![];
        let gone: std::collections::HashSet<i64> = ids.iter().copied().collect();
        let paired: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|id| netted.contains(id))
            .collect();
        if !paired.is_empty() {
            let from = chrono::NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
            let to = chrono::NaiveDate::from_ymd_opt(2999, 12, 31).unwrap();
            let txns = self.db.txns_between(from, to).map_err(|e| e.to_string())?;
            for id in paired {
                let Some(t) = txns.iter().find(|t| t.id == id) else {
                    continue;
                };
                let partner = txns
                    .iter()
                    .filter(|p| {
                        netted.contains(&p.id)
                            && !gone.contains(&p.id)
                            && !partners.contains(&p.id)
                            && p.account == t.account
                            && p.amount.cents() == -t.amount.cents()
                            && same_payee(&p.payee, &t.payee)
                    })
                    .min_by_key(|p| ((p.day - t.day).num_days().abs(), p.id));
                if let Some(p) = partner {
                    partners.push(p.id);
                }
            }
        }
        let today = (self.clock)().format("%Y-%m-%d").to_string();
        let n = self
            .db
            .delete_txns(ids, &today)
            .map_err(|e| e.to_string())?;
        if !partners.is_empty() {
            self.db
                .set_netted(&partners, false)
                .map_err(|e| e.to_string())?;
            self.mark_refunds()?;
        }
        self.purge_old_trash()?;
        Ok(n)
    }

    /// Lines deleted in the last 30 days, newest first.
    pub fn recently_deleted(&self) -> Result<Vec<TrashedTxn>, String> {
        self.purge_old_trash()?;
        self.db.trashed_txns().map_err(|e| e.to_string())
    }

    /// Put a deleted line back. Its refund pairing is worked out again.
    pub fn restore_transaction(&mut self, id: i64) -> Result<(), String> {
        self.require_edit()?;
        self.acting("restore", |a| {
            a.db.restore_txn(id).map_err(|e| match e {
                fin_db::DbError::NotFound(m) | fin_db::DbError::Invalid(m) => m,
                other => other.to_string(),
            })
        })?;
        self.db
            .set_netted(&[id], false)
            .map_err(|e| e.to_string())?;
        self.db
            .set_refund(&[id], false)
            .map_err(|e| e.to_string())?;
        self.mark_refunds()?;
        Ok(())
    }
}
