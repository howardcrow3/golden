//! Changes an assistant suggests, which wait for the person's OK in Golden.
//!
//! Assistants never change data themselves. With "Let assistants suggest changes" on, a suggest
//! tool checks the change and stores it here as a proposal; Golden shows it, and only the person
//! pressing Approve in the app applies it, through the same checks as doing it by hand (the
//! licence lock, closed months, valid categories). Each proposal is its own setting row, so the
//! app and `golden --mcp` never overwrite each other, and the status moves from pending exactly
//! once.
use crate::App;
use fin_core::Money;
use serde::{Deserialize, Serialize};

/// Remembered choice: "on" lets assistants suggest changes. Anything else means off.
pub const SUGGEST_KEY: &str = "mcp_suggest";
/// Each proposal lives in the setting `mcp_proposal:<id>`.
pub const PREFIX: &str = "mcp_proposal:";
/// Most proposals waiting at once, so an assistant can't bury the person in them.
pub const MAX_PENDING: usize = 25;
/// Decided proposals kept for the record.
pub const KEEP_DECIDED: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProposedChange {
    /// Give a transaction a category (and with `remember`, file the merchant that way from now on).
    Category {
        txn_id: i64,
        category: String,
        remember: bool,
    },
    /// Replace a transaction's note and tags.
    Note {
        txn_id: i64,
        note: String,
        tags: String,
    },
    /// Add or update a savings goal.
    Goal { goal: crate::goals::Goal },
    /// Set a category's monthly budget (0 removes it; "total" is the overall budget).
    Budget {
        category: String,
        monthly_cents: i64,
    },
    /// Save a what-if as a named scenario.
    Scenario { name: String, question: String },
    /// Put a regular payment on (or take it off) the "to cancel" list. Golden never contacts
    /// anyone; the list only keeps it in view until it stops.
    CancelMark { payee: String, on: bool },
    /// File a merchant under a category from now on (learned from one of its transactions).
    Rule { txn_id: i64, category: String },
    /// Split a transaction across categories; the parts add up to its amount.
    Split {
        txn_id: i64,
        parts: Vec<crate::transactions::SplitPart>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Approved,
    Declined,
    /// Approved, but the change could no longer be made (see `result`).
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    /// Seconds since 1970 (UTC).
    pub at: i64,
    pub change: ProposedChange,
    /// What the change does, in plain words, worked out when it was suggested.
    pub summary: String,
    /// Why the assistant suggests it, in its own words (shown as such).
    pub reason: String,
    pub status: Status,
    /// What happened when it was approved or why it failed.
    pub result: Option<String>,
    /// Set when Ask suggested it as part of a group the person reviews together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<String>,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Sortable, unique enough for one person's suggestions: time in microseconds plus a counter.
fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let micros = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros())
        .unwrap_or(0);
    format!(
        "{micros:020}-{:05}-{:05}",
        std::process::id() % 100_000,
        N.fetch_add(1, Ordering::Relaxed) % 100_000
    )
}

fn clip(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

impl App {
    pub fn suggestions_allowed(&self) -> Result<bool, String> {
        Ok(self
            .db
            .get_setting(SUGGEST_KEY)
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some("on"))
    }

    pub fn set_suggestions_allowed(&self, on: bool) -> Result<(), String> {
        self.db
            .set_setting(SUGGEST_KEY, if on { "on" } else { "off" })
            .map_err(|e| e.to_string())
    }

    /// Every proposal, newest first.
    pub fn proposals(&self) -> Result<Vec<Proposal>, String> {
        let mut out: Vec<Proposal> = self
            .db
            .settings_with_prefix(PREFIX)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|(_, v)| serde_json::from_str(&v).ok())
            .collect();
        out.reverse();
        Ok(out)
    }

    pub fn pending_proposals(&self) -> Result<Vec<Proposal>, String> {
        Ok(self
            .proposals()?
            .into_iter()
            .filter(|p| p.status == Status::Pending)
            .collect())
    }

    /// Check a suggested change and store it for the person to approve. Refused while
    /// suggestions are off, when the app can't be edited (trial over), when too many wait, or
    /// when the change doesn't make sense now.
    pub fn propose(&self, change: ProposedChange, reason: &str) -> Result<Proposal, String> {
        if !self.suggestions_allowed()? {
            return Err("Suggesting changes is off in Golden. The person can turn on \"Let assistants suggest changes\" in Golden's Settings, Assistants.".into());
        }
        self.require_edit()?;
        if self.pending_proposals()?.len() >= MAX_PENDING {
            return Err(format!("{MAX_PENDING} suggestions are already waiting for the person in Golden. Ask them to review those first."));
        }
        self.store_proposal(change, reason, None)
    }

    /// Check and store a proposal. Ask uses this directly: the person asked in Golden itself,
    /// so the outside-assistant switch and limit don't apply, but they still approve each change.
    pub(crate) fn store_proposal(
        &self,
        change: ProposedChange,
        reason: &str,
        batch: Option<&str>,
    ) -> Result<Proposal, String> {
        let (change, summary) = self.check_change(change)?;
        let p = Proposal {
            id: new_id(),
            at: now_secs(),
            change,
            summary,
            reason: clip(reason, 300),
            status: Status::Pending,
            result: None,
            batch: batch.map(String::from),
        };
        let text = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        self.db
            .set_setting(&format!("{PREFIX}{}", p.id), &text)
            .map_err(|e| e.to_string())?;
        Ok(p)
    }

    fn txn_words(&self, id: i64) -> Result<(fin_db::ledger::Txn, String), String> {
        let t = self.db.get_txn(id).map_err(|_| {
            format!("There is no transaction {id}. Use the transactions tool to find ids.")
        })?;
        let words = format!("{} {} on {}", t.payee, t.amount, t.day);
        Ok((t, words))
    }

    /// The change cleaned up, and its plain-words summary.
    fn check_change(&self, change: ProposedChange) -> Result<(ProposedChange, String), String> {
        Ok(match change {
            ProposedChange::Category {
                txn_id,
                category,
                remember,
            } => {
                let category = clip(&category, 60);
                if category.is_empty() {
                    return Err("Give a category.".into());
                }
                let (t, words) = self.txn_words(txn_id)?;
                let from = t.category.as_deref().unwrap_or("no category");
                let summary = format!(
                    "File {words} under {category} (now {from}){}",
                    if remember {
                        ", and file this merchant that way from now on"
                    } else {
                        ""
                    }
                );
                (
                    ProposedChange::Category {
                        txn_id,
                        category,
                        remember,
                    },
                    summary,
                )
            }
            ProposedChange::Note { txn_id, note, tags } => {
                let (note, tags) = (clip(&note, 500), clip(&tags, 200));
                let (_, words) = self.txn_words(txn_id)?;
                let summary = format!(
                    "Note on {words}: \"{note}\"{}",
                    if tags.is_empty() {
                        String::new()
                    } else {
                        format!(", tags: {tags}")
                    }
                );
                (ProposedChange::Note { txn_id, note, tags }, summary)
            }
            ProposedChange::Goal { mut goal } => {
                goal.name = clip(&goal.name, 60);
                if goal.name.is_empty() || goal.target_cents <= 0 || goal.saved_cents < 0 {
                    return Err("A goal needs a name, a target above zero and a saved amount of zero or more.".into());
                }
                crate::parse_day(&goal.by_date)?;
                let summary = format!(
                    "Savings goal \"{}\": {} by {} ({} saved so far)",
                    goal.name,
                    Money::from_cents(goal.target_cents),
                    goal.by_date,
                    Money::from_cents(goal.saved_cents)
                );
                (ProposedChange::Goal { goal }, summary)
            }
            ProposedChange::Budget {
                category,
                monthly_cents,
            } => {
                let mut category = clip(&category, 60);
                if category.eq_ignore_ascii_case("total") {
                    category = crate::budget::TOTAL.to_string();
                }
                if category.is_empty() || !(0..=10_000_000_000).contains(&monthly_cents) {
                    return Err("Give a category and a monthly amount from 0 up.".into());
                }
                let summary = if monthly_cents == 0 {
                    format!("Remove the monthly budget for {category}")
                } else if category == crate::budget::TOTAL {
                    format!(
                        "Overall monthly budget of {}",
                        Money::from_cents(monthly_cents)
                    )
                } else {
                    format!(
                        "Monthly budget of {} for {category}",
                        Money::from_cents(monthly_cents)
                    )
                };
                (
                    ProposedChange::Budget {
                        category,
                        monthly_cents,
                    },
                    summary,
                )
            }
            ProposedChange::CancelMark { payee, on } => {
                let payee = clip(&payee, 100);
                if payee.is_empty() {
                    return Err("Give the payee exactly as the recurring tool shows it.".into());
                }
                let summary = if on {
                    format!("Add {payee} to your list of payments to cancel")
                } else {
                    format!("Take {payee} off your list of payments to cancel")
                };
                (ProposedChange::CancelMark { payee, on }, summary)
            }
            ProposedChange::Rule { txn_id, category } => {
                let category = clip(&category, 60);
                if category.is_empty() {
                    return Err("Give a category.".into());
                }
                let (t, _) = self.txn_words(txn_id)?;
                let summary = format!(
                    "Remember: file {} under {category} from now on",
                    fin_ledger::normalize::merchant_key(&t.payee)
                );
                (ProposedChange::Rule { txn_id, category }, summary)
            }
            ProposedChange::Split { txn_id, parts } => {
                let (t, words) = self.txn_words(txn_id)?;
                if parts.len() < 2 || parts.iter().map(|p| p.cents).sum::<i64>() != t.amount.cents()
                {
                    return Err("A split needs two or more parts that add up to the amount.".into());
                }
                let list: Vec<String> = parts
                    .iter()
                    .map(|p| format!("{} {}", Money::from_cents(p.cents.abs()), p.category))
                    .collect();
                let summary = format!("Split {words}: {}", list.join(", "));
                (ProposedChange::Split { txn_id, parts }, summary)
            }
            ProposedChange::Scenario { name, question } => {
                let (name, question) = (clip(&name, 60), clip(&question, 300));
                if name.is_empty() {
                    return Err("Give the scenario a name.".into());
                }
                let prep = self.prepare_whatif(&question, (self.clock)())?;
                if prep.changes.is_empty() {
                    return Err(format!("Golden couldn't turn \"{question}\" into a plan change. Try the what_if tool first."));
                }
                let summary = format!("Save scenario \"{name}\": {}", prep.descriptions.join("; "));
                (ProposedChange::Scenario { name, question }, summary)
            }
        })
    }

    fn decide(&self, id: &str, status: Status, result: Option<String>) -> Result<Proposal, String> {
        let key = format!("{PREFIX}{id}");
        let old = self
            .db
            .get_setting(&key)
            .map_err(|e| e.to_string())?
            .ok_or("That suggestion is gone.")?;
        let mut p: Proposal = serde_json::from_str(&old).map_err(|e| e.to_string())?;
        if p.status != Status::Pending {
            return Err("That suggestion was already decided.".into());
        }
        p.status = status;
        p.result = result;
        let new = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        if !self
            .db
            .replace_setting_if(&key, &old, &new)
            .map_err(|e| e.to_string())?
        {
            return Err("That suggestion was already decided.".into());
        }
        self.prune_decided()?;
        Ok(p)
    }

    fn prune_decided(&self) -> Result<(), String> {
        let decided: Vec<Proposal> = self
            .proposals()?
            .into_iter()
            .filter(|p| p.status != Status::Pending)
            .collect();
        for p in decided.iter().skip(KEEP_DECIDED) {
            self.db
                .delete_setting(&format!("{PREFIX}{}", p.id))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn decline_proposal(&self, id: &str) -> Result<Proposal, String> {
        self.decide(id, Status::Declined, None)
    }

    /// Make the change, through the same function (and checks) as doing it by hand. A change
    /// that no longer works is marked failed with the reason, and the error is returned.
    pub fn approve_proposal(&mut self, id: &str) -> Result<Proposal, String> {
        let p = self
            .pending_proposals()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or("That suggestion is gone or was already decided.")?;
        // Claim it first, so the same suggestion can't be made twice.
        self.decide(id, Status::Approved, None)?;
        let change = p.change.clone();
        let who = if p.batch.is_some() {
            "ask"
        } else {
            "assistant"
        };
        let done = self.acting(who, |a| a.make_change(&change));
        let key = format!("{PREFIX}{id}");
        let mut out = p;
        match &done {
            Ok(what) => {
                out.status = Status::Approved;
                out.result = Some(what.clone());
            }
            Err(e) => {
                out.status = Status::Failed;
                out.result = Some(e.clone());
            }
        }
        let text = serde_json::to_string(&out).map_err(|e| e.to_string())?;
        self.db
            .set_setting(&key, &text)
            .map_err(|e| e.to_string())?;
        done.map(|_| out)
    }

    fn make_change(&mut self, change: &ProposedChange) -> Result<String, String> {
        match change {
            ProposedChange::Category {
                txn_id,
                category,
                remember,
            } => {
                let r = self.set_category(*txn_id, category, *remember)?;
                Ok(if r.also_updated > 0 {
                    format!(
                        "Filed under {}, plus {} more from the same merchant.",
                        r.category, r.also_updated
                    )
                } else {
                    format!("Filed under {}.", r.category)
                })
            }
            ProposedChange::Note { txn_id, note, tags } => {
                self.set_note_tags(*txn_id, note, tags)?;
                Ok("Note saved.".into())
            }
            ProposedChange::Goal { goal } => {
                // An assistant can't see account links: keep the ones the goal already has.
                let mut g = goal.clone();
                if g.links.is_empty() {
                    g.links = self.goal_links(&g.name)?;
                }
                self.set_goal(g)?;
                Ok("Goal saved.".into())
            }
            ProposedChange::Budget {
                category,
                monthly_cents,
            } => {
                self.set_budget(category, *monthly_cents)?;
                Ok("Budget saved.".into())
            }
            ProposedChange::CancelMark { payee, on } => {
                self.set_cancel_mark(payee, *on)?;
                Ok(if *on {
                    "Added to the to-cancel list."
                } else {
                    "Taken off the to-cancel list."
                }
                .into())
            }
            ProposedChange::Rule { txn_id, category } => {
                let r = self.set_category(*txn_id, category, true)?;
                Ok(if r.also_updated > 0 {
                    format!(
                        "Remembered, and filed {} more from the same merchant.",
                        r.also_updated
                    )
                } else {
                    "Remembered.".into()
                })
            }
            ProposedChange::Split { txn_id, parts } => {
                self.set_splits(*txn_id, parts.clone())?;
                Ok("Split saved.".into())
            }
            ProposedChange::Scenario { name, question } => {
                let today = (self.clock)();
                let prep = self.prepare_whatif(question, today)?;
                if prep.changes.is_empty() {
                    return Err("The plan has changed and that what-if no longer applies.".into());
                }
                let s = self.save_scenario(name, &prep.changes, today)?;
                Ok(format!("Saved as scenario {}.", s.id))
            }
        }
    }
}
