//! Smart rules in the app: saved in the database, previewed on existing lines before they
//! change anything, applied to existing lines on request, and run on every new line from a
//! statement import or a bank sync.
//!
//! What a rule never does: touch a line in a closed month, a matched pair (transfer, refund,
//! duplicate) or a line filed as Transfer (unless the rule asks for Transfer lines by name),
//! or re-split a line that is already split. So rules can't make anything count twice.
use crate::business::{far_future, far_past, side_filter};
use crate::split_rules::{parts_for, SplitShare};
use crate::App;
use fin_ledger::smart_rules::{evaluate, next_id, Facts, Outcome};
pub use fin_ledger::smart_rules::{
    Actions, Conditions, MerchantCondition, Share, SmartRule, TextMatch,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

pub const SMART_RULES_KEY: &str = "smart_rules";
/// The tag that counts a line toward a goal: `goal:` and the goal's id.
pub const GOAL_TAG: &str = "goal:";
/// Lines with an id above this are new to the rules.
const LAST_SEEN_KEY: &str = "smart_rules_last_id";
const PREVIEW_ROWS: usize = 200;

/// A saved rule with its plain-English summary.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SmartRuleRow {
    #[serde(flatten)]
    pub rule: SmartRule,
    pub summary: String,
}

/// One existing line a rule would change, and how.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLine {
    pub id: i64,
    pub day: String,
    pub payee: String,
    pub amount_cents: i64,
    pub account: String,
    /// Each change in words: "Category: Groceries → Household".
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RulePreview {
    pub summary: String,
    /// Lines the rule matches.
    pub matched: usize,
    /// Of those, lines it would change (the rest already look that way).
    pub would_change: usize,
    /// Matches left alone because their month is closed.
    pub closed: usize,
    /// The first lines it would change, newest first.
    pub lines: Vec<PreviewLine>,
}

/// One line's current state, as the rules see and change it.
struct LineState {
    id: i64,
    day: chrono::NaiveDate,
    payee: String,
    cents: i64,
    account: i64,
    category: Option<String>,
    owner: String,
    merchant: Option<String>,
    tags: Vec<String>,
    note: String,
    hidden: bool,
    side: Option<String>,
    split: bool,
    /// The category's parent, when it is a subcategory.
    parent: Option<String>,
}

struct Ledger {
    lines: Vec<LineState>,
    accounts: HashMap<i64, String>,
}

fn tags_of(s: &str) -> Vec<String> {
    s.split(',')
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

/// What `o` would change on `l`, in words. Empty when the line already looks that way.
fn changes(l: &LineState, o: &Outcome) -> Vec<String> {
    let mut out = vec![];
    if let Some(n) = &o.rename {
        if l.merchant.as_deref() != Some(n.as_str()) {
            out.push(format!("Name: {}", n));
        }
    }
    if let Some(c) = &o.category {
        if !l.split && l.category.as_deref() != Some(c.as_str()) {
            let was = l.category.as_deref().unwrap_or("Uncategorized");
            out.push(format!("Category: {was} → {c}"));
        }
    }
    if !o.split.is_empty() && !l.split && parts_for(l.cents, &shares(o)).is_some() {
        let parts: Vec<String> = o
            .split
            .iter()
            .map(|s| format!("{}% {}", s.basis_points as f64 / 100.0, s.category))
            .collect();
        out.push(format!("Split: {}", parts.join(" / ")));
    }
    let new_tags: Vec<&String> = o
        .add_tags
        .iter()
        .filter(|t| !l.tags.contains(&t.to_lowercase()))
        .collect();
    if !new_tags.is_empty() {
        let t: Vec<&str> = new_tags.iter().map(|s| s.as_str()).collect();
        out.push(format!("Tags: +{}", t.join(", +")));
    }
    if let Some(s) = &o.side {
        if l.side.as_deref() != Some(s.as_str()) {
            out.push(format!("Side: {s}"));
        }
    }
    if o.hide && !l.hidden {
        out.push("Hidden from totals".into());
    }
    if let Some(g) = &o.goal {
        if !l.tags.contains(&format!("{GOAL_TAG}{g}")) {
            out.push("Counts toward a goal".into());
        }
    }
    out
}

/// The outcome to use on a line: all of it on a line rules may change, only the goal link on a
/// transfer or matched pair (which changes no category or amount, so nothing counts twice).
fn outcome_for(l: &LineState, netted: &HashSet<i64>, rules: &[SmartRule]) -> Option<Outcome> {
    let o = evaluate(rules, &facts(l))?;
    if eligible(l, netted, rules) {
        return Some(o);
    }
    o.goal.is_some().then(|| Outcome {
        goal: o.goal,
        rules: o.rules,
        ..Default::default()
    })
}

fn shares(o: &Outcome) -> Vec<SplitShare> {
    o.split
        .iter()
        .map(|s| SplitShare {
            category: s.category.clone(),
            basis_points: s.basis_points,
            side: s.side.clone(),
        })
        .collect()
}

/// Whether rules may touch a line at all.
fn eligible(l: &LineState, netted: &HashSet<i64>, rules: &[SmartRule]) -> bool {
    if netted.contains(&l.id) {
        return false;
    }
    if l.category.as_deref() == Some(crate::transfers::CATEGORY) {
        // Only a rule that names Transfer lines may change them.
        return rules.iter().any(|r| {
            r.when
                .categories
                .iter()
                .any(|c| c.eq_ignore_ascii_case(crate::transfers::CATEGORY))
        });
    }
    true
}

impl App {
    /// Saved rules, in the order they run.
    pub fn smart_rules(&self) -> Result<Vec<SmartRuleRow>, String> {
        Ok(self
            .load_smart_rules()?
            .into_iter()
            .map(|rule| SmartRuleRow {
                summary: rule.describe(),
                rule,
            })
            .collect())
    }

    pub(crate) fn load_smart_rules(&self) -> Result<Vec<SmartRule>, String> {
        match self
            .db
            .get_setting(SMART_RULES_KEY)
            .map_err(|e| e.to_string())?
        {
            Some(j) => serde_json::from_str(&j).map_err(|e| format!("saved rules: {e}")),
            None => Ok(vec![]),
        }
    }

    fn store_smart_rules(&self, rules: &[SmartRule]) -> Result<(), String> {
        let json = serde_json::to_string(rules).map_err(|e| e.to_string())?;
        self.db
            .set_setting(SMART_RULES_KEY, &json)
            .map_err(|e| e.to_string())?;
        // From now on, only lines that arrive later are "new" to the rules.
        self.mark_rules_seen()
    }

    pub(crate) fn mark_rules_seen(&self) -> Result<(), String> {
        let max = self
            .db
            .txns_between(far_past(), far_future())
            .map_err(|e| e.to_string())?
            .iter()
            .map(|t| t.id)
            .max()
            .unwrap_or(0);
        self.db
            .set_setting(LAST_SEEN_KEY, &max.to_string())
            .map_err(|e| e.to_string())
    }

    /// Save a rule: a new one (id 0) goes at the end. Existing lines are not changed; use
    /// `preview_smart_rule` and `apply_smart_rule` for those.
    pub fn save_smart_rule(&mut self, mut rule: SmartRule) -> Result<SmartRuleRow, String> {
        self.require_edit()?;
        if let Some(p) = rule.problem() {
            return Err(p);
        }
        for s in &rule.then.split {
            side_filter(s.side.as_deref())?;
        }
        if let Some(g) = &rule.then.goal {
            if !self
                .goals()?
                .iter()
                .any(|x| x.id.eq_ignore_ascii_case(g.trim()))
            {
                return Err("That goal no longer exists.".into());
            }
        }
        rule.name = rule.name.trim().to_string();
        let mut rules = self.load_smart_rules()?;
        if rule.id <= 0 {
            rule.id = next_id(&rules);
            rules.push(rule.clone());
        } else {
            let at = rules
                .iter()
                .position(|r| r.id == rule.id)
                .ok_or("That rule no longer exists.")?;
            rules[at] = rule.clone();
        }
        self.store_smart_rules(&rules)?;
        Ok(SmartRuleRow {
            summary: rule.describe(),
            rule,
        })
    }

    /// Forget a rule. Lines it already changed keep their changes.
    pub fn delete_smart_rule(&mut self, id: i64) -> Result<(), String> {
        self.require_edit()?;
        let mut rules = self.load_smart_rules()?;
        let before = rules.len();
        rules.retain(|r| r.id != id);
        if rules.len() == before {
            return Err("That rule no longer exists.".into());
        }
        self.store_smart_rules(&rules)
    }

    /// Move a rule one place earlier (`up`) or later in the running order.
    pub fn move_smart_rule(&mut self, id: i64, up: bool) -> Result<(), String> {
        self.require_edit()?;
        let mut rules = self.load_smart_rules()?;
        let at = rules
            .iter()
            .position(|r| r.id == id)
            .ok_or("That rule no longer exists.")?;
        let to = if up {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|i| *i < rules.len())
        };
        if let Some(to) = to {
            rules.swap(at, to);
            self.store_smart_rules(&rules)?;
        }
        Ok(())
    }

    fn ledger_state(&self, newer_than: Option<i64>) -> Result<Ledger, String> {
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        let accounts: HashMap<i64, String> = db
            .accounts()
            .map_err(e)?
            .into_iter()
            .map(|(id, n, _, _)| (id.0, n))
            .collect();
        let extras = db.txn_extras().map_err(e)?;
        let merchants = db.txn_merchants().map_err(e)?;
        let hidden = db.hidden_ids().map_err(e)?;
        let sides = db.txn_sides().map_err(e)?;
        let splits = db.all_splits().map_err(e)?;
        let owners = self.owners()?;
        let parents = self.category_parents();
        let lines = db
            .txns_between(far_past(), far_future())
            .map_err(e)?
            .into_iter()
            .filter(|t| newer_than.is_none_or(|n| t.id > n))
            .map(|t| {
                let (note, tags) = extras.get(&t.id).cloned().unwrap_or_default();
                LineState {
                    id: t.id,
                    day: t.day,
                    cents: t.amount.cents(),
                    account: t.account.0,
                    owner: owners.line(t.id, t.account.0).as_str().to_string(),
                    merchant: merchants.get(&t.id).cloned(),
                    tags: tags_of(&tags),
                    note,
                    hidden: hidden.contains(&t.id),
                    side: sides.get(&t.id).map(|s| s.as_str().to_string()),
                    split: splits.contains_key(&t.id),
                    parent: t
                        .category
                        .as_deref()
                        .and_then(|c| parents.get(c))
                        .filter(|p| !p.is_empty())
                        .cloned(),
                    category: t.category,
                    payee: t.payee,
                }
            })
            .collect();
        Ok(Ledger { lines, accounts })
    }

    fn netted_set(&self) -> Result<HashSet<i64>, String> {
        Ok(self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect())
    }

    /// What `rule` would do to existing lines, without changing anything. The rule need not be
    /// saved yet.
    pub fn preview_smart_rule(&self, rule: &SmartRule) -> Result<RulePreview, String> {
        if let Some(p) = rule.problem() {
            return Err(p);
        }
        let rule = SmartRule {
            enabled: true,
            ..rule.clone()
        };
        let state = self.ledger_state(None)?;
        let netted = self.netted_set()?;
        let one = std::slice::from_ref(&rule);
        let mut matched = 0;
        let mut closed = 0;
        let mut lines = vec![];
        for l in state.lines.iter().rev() {
            let Some(o) = outcome_for(l, &netted, one) else {
                continue;
            };
            matched += 1;
            let c = changes(l, &o);
            if c.is_empty() {
                continue;
            }
            if self.is_month_closed(l.day)? {
                closed += 1;
                continue;
            }
            lines.push(PreviewLine {
                id: l.id,
                day: l.day.format("%Y-%m-%d").to_string(),
                payee: l.payee.clone(),
                amount_cents: l.cents,
                account: state.accounts.get(&l.account).cloned().unwrap_or_default(),
                changes: c,
            });
        }
        let would_change = lines.len();
        lines.truncate(PREVIEW_ROWS);
        Ok(RulePreview {
            summary: rule.describe(),
            matched,
            would_change,
            closed,
            lines,
        })
    }

    /// Apply one saved rule to every existing line it matches (open months only). Returns how
    /// many lines changed.
    pub fn apply_smart_rule(&mut self, id: i64) -> Result<usize, String> {
        self.require_edit()?;
        let rule = self
            .load_smart_rules()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or("That rule no longer exists.")?;
        let rule = SmartRule {
            enabled: true,
            ..rule
        };
        let state = self.ledger_state(None)?;
        self.apply_rules_to(&[rule], &state.lines)
    }

    /// Run every saved rule over lines that arrived since the rules last ran (after an import
    /// or a bank sync). Returns how many lines changed.
    pub(crate) fn apply_smart_rules_to_new(&self) -> Result<usize, String> {
        let before = self.db.history_actor().map_err(|e| e.to_string())?;
        self.db
            .set_history_actor(Some("rule"))
            .map_err(|e| e.to_string())?;
        let out = self.apply_smart_rules_to_new_logged();
        let _ = self.db.set_history_actor(before.as_deref());
        out
    }

    fn apply_smart_rules_to_new_logged(&self) -> Result<usize, String> {
        let rules = self.load_smart_rules()?;
        let last: i64 = self
            .db
            .get_setting(LAST_SEEN_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if rules.iter().all(|r| !r.enabled) {
            self.mark_rules_seen()?;
            return Ok(0);
        }
        let state = self.ledger_state(Some(last))?;
        let n = self.apply_rules_to(&rules, &state.lines)?;
        self.mark_rules_seen()?;
        Ok(n)
    }

    fn apply_rules_to(&self, rules: &[SmartRule], lines: &[LineState]) -> Result<usize, String> {
        let netted = self.netted_set()?;
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        let mut changed = 0;
        for l in lines {
            let Some(o) = outcome_for(l, &netted, rules) else {
                continue;
            };
            if changes(l, &o).is_empty() || self.is_month_closed(l.day)? {
                continue;
            }
            if let Some(n) = &o.rename {
                db.set_txn_merchant(l.id, Some(n)).map_err(e)?;
            }
            if let Some(c) = &o.category {
                if !l.split {
                    db.set_txn_category(l.id, Some(c)).map_err(e)?;
                }
            }
            if !o.split.is_empty() && !l.split {
                if let Some(parts) = parts_for(l.cents, &shares(&o)) {
                    let mut list = vec![];
                    for p in parts {
                        list.push((p.category, p.cents, side_filter(p.side.as_deref())?));
                    }
                    db.set_sided_splits(l.id, &list).map_err(e)?;
                }
            }
            let goal_tag = o
                .goal
                .as_ref()
                .map(|g| format!("{GOAL_TAG}{}", g.to_lowercase()));
            if !o.add_tags.is_empty() || goal_tag.is_some() {
                let mut tags = l.tags.clone();
                if let Some(gt) = &goal_tag {
                    // A line counts toward one goal: a newer link replaces an older one.
                    tags.retain(|t| !t.starts_with(GOAL_TAG));
                    tags.push(gt.clone());
                }
                for t in &o.add_tags {
                    let t = t.to_lowercase();
                    if !tags.contains(&t) {
                        tags.push(t);
                    }
                }
                db.set_txn_note_tags(l.id, &l.note, &tags.join(","))
                    .map_err(e)?;
            }
            if let Some(s) = &o.side {
                // Set like a hand choice, so remembered merchant sides don't move it back.
                db.set_txn_side(l.id, side_filter(Some(s))?).map_err(e)?;
            }
            if o.hide && !l.hidden {
                db.set_txn_hidden(l.id, true).map_err(e)?;
            }
            changed += 1;
        }
        Ok(changed)
    }

    /// Show a line under its own merchant name (`None` or blank goes back to the bank's text).
    pub fn set_merchant_name(&mut self, id: i64, name: Option<&str>) -> Result<(), String> {
        self.require_edit()?;
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_merchant(id, name)
            .map_err(|e| e.to_string())
    }

    /// Hide a line from spending, income and budgets, or bring it back. Its money still counts
    /// in the account balance.
    pub fn set_hidden(&mut self, id: i64, hidden: bool) -> Result<(), String> {
        self.require_edit()?;
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_hidden(id, hidden)
            .map_err(|e| e.to_string())
    }
}

fn facts(l: &LineState) -> Facts<'_> {
    Facts {
        payee: &l.payee,
        cents: l.cents,
        account: l.account,
        owner: &l.owner,
        category: l.category.as_deref(),
        parent: l.parent.as_deref(),
    }
}
