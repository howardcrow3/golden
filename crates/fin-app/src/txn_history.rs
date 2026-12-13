//! History on each transaction, with undo (PLAT-09). The database records every change by
//! trigger (`fin_db::history`); this names who made it and words it for people.
use crate::App;
use serde::Serialize;

/// One change, worded for the history panel.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub at: String,
    pub what: String,
    pub who: String,
    /// True when Undo can put the line back as it was before this change.
    pub can_undo: bool,
}

const UNDOABLE: &[&str] = &[
    "category", "hidden", "note", "tags", "merchant", "side", "owner",
];

fn who_label(who: &str) -> String {
    match who {
        "you" => "You",
        "rule" => "A rule",
        "ask" => "Ask",
        "assistant" => "An AI assistant",
        "bank" => "Bank sync",
        "statement" | "import" => "Statement import",
        "restore" => "You (restored)",
        other => other,
    }
    .to_string()
}

impl App {
    /// Run `f` with its changes logged as made by `who`; the previous actor comes back after.
    pub(crate) fn acting<T>(
        &mut self,
        who: &str,
        f: impl FnOnce(&mut App) -> Result<T, String>,
    ) -> Result<T, String> {
        let before = self.db.history_actor().map_err(|e| e.to_string())?;
        self.db
            .set_history_actor(Some(who))
            .map_err(|e| e.to_string())?;
        let out = f(self);
        let _ = self.db.set_history_actor(before.as_deref());
        out
    }

    fn cat_name(&self, v: Option<&str>) -> String {
        v.and_then(|s| s.parse::<i64>().ok())
            .and_then(|id| self.db.category_name(id).ok().flatten())
            .unwrap_or_else(|| "no category".into())
    }

    fn describe(
        &self,
        field: &str,
        who: &str,
        before: Option<&str>,
        after: Option<&str>,
    ) -> String {
        let text = |v: Option<&str>| v.filter(|s| !s.is_empty()).unwrap_or("nothing").to_string();
        match field {
            "added" => match who {
                "bank" => "Added by bank sync".into(),
                "restore" => "Restored from Recently deleted".into(),
                _ => "Added from a statement".into(),
            },
            "category" => format!(
                "Category: {} → {}",
                self.cat_name(before),
                self.cat_name(after)
            ),
            "hidden" => {
                if after == Some("1") {
                    "Hidden from spending, income and budgets".into()
                } else {
                    "Counted again".into()
                }
            }
            "note" => format!("Note: {} → {}", text(before), text(after)),
            "tags" => format!("Tags: {} → {}", text(before), text(after)),
            "merchant" => format!("Shown as: {} → {}", text(before), text(after)),
            "side" => format!("Personal or business: {} → {}", text(before), text(after)),
            "owner" => format!("Whose: {} → {}", text(before), text(after)),
            "split" => format!("Split: {} → {}", text(before), text(after)),
            other => other.to_string(),
        }
    }

    /// A line's history, newest first.
    pub fn transaction_history(&self, id: i64) -> Result<Vec<HistoryEntry>, String> {
        let rows = self.db.txn_history(id).map_err(|e| e.to_string())?;
        let mut latest_seen = std::collections::HashSet::new();
        let mut out = vec![];
        for r in rows {
            // Only the newest change to each field can be undone, and only while the line
            // still holds what that change left.
            let newest = latest_seen.insert(r.field.clone());
            let can_undo = newest
                && UNDOABLE.contains(&r.field.as_str())
                && self
                    .db
                    .txn_field_raw(id, &r.field)
                    .map_err(|e| e.to_string())?
                    == r.after;
            out.push(HistoryEntry {
                id: r.id,
                at: r.at.clone(),
                what: self.describe(&r.field, &r.who, r.before.as_deref(), r.after.as_deref()),
                who: who_label(&r.who),
                can_undo,
            });
        }
        Ok(out)
    }

    /// Put a line back as it was before one change.
    pub fn undo_history(&mut self, entry_id: i64) -> Result<(), String> {
        self.require_edit()?;
        let e = self
            .db
            .history_entry(entry_id)
            .map_err(|e| e.to_string())?
            .ok_or("That change is no longer in the history.")?;
        let t = self.db.get_txn(e.txn_id).map_err(|e| e.to_string())?;
        self.ensure_open(t.day)?;
        let ok = self
            .transaction_history(e.txn_id)?
            .iter()
            .any(|h| h.id == entry_id && h.can_undo);
        if !ok {
            return Err("This line has changed since, so that change can't be undone.".into());
        }
        self.acting("you", |a| {
            a.db.set_txn_field_raw(e.txn_id, &e.field, e.before.as_deref())
                .map_err(|e| e.to_string())
        })
    }
}
