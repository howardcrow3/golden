//! Savings goals: a target, a date, what's already set aside, and what that asks of each month.
//!
//! Whether a goal is within reach compares the monthly amount it needs with what the household
//! actually kept per month over the last three completed months. Nothing is reserved or moved;
//! this is arithmetic on the person's own numbers.
use crate::{parse_day, App};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

const KEY: &str = "goals";
const MAX_GOALS: usize = 30;
const MAX_CENTS: i64 = 100_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub target_cents: i64,
    pub saved_cents: i64,
    /// YYYY-MM-DD
    pub by_date: String,
    /// Accounts whose balance fills this goal; with any, `saved_cents` is worked out from them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<GoalLink>,
}

/// One account counted towards a goal: its whole balance, or a set amount of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalLink {
    pub account_id: i64,
    /// A set amount; none means whatever the account holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GoalRow {
    /// The goal's stable id (empty only for a goal saved before ids, until it is read once).
    pub id: String,
    pub name: String,
    pub target_cents: i64,
    pub saved_cents: i64,
    pub by_date: String,
    /// Whole months from today to the date (0 once it has passed).
    pub months_left: i64,
    pub monthly_needed_cents: i64,
    /// 0 to 100, rounded down.
    pub percent: i64,
    /// done, on_track, behind, past_due, or unknown (no history to compare with).
    pub status: String,
    /// What the household has been keeping per month, when there is history.
    pub typical_monthly_cents: Option<i64>,
    pub links: Vec<GoalLink>,
    /// Names of the linked accounts, for "filled from Savings".
    pub linked_accounts: Vec<String>,
}

fn months_between(from: NaiveDate, to: NaiveDate) -> i64 {
    let m = (to.year() - from.year()) as i64 * 12 + to.month() as i64 - from.month() as i64;
    // A part month still has to be saved for: round the remaining days up.
    if to.day() > from.day() {
        m + 1
    } else {
        m
    }
}

impl App {
    /// The Base plan's goals. Goals saved before they had ids get them here, once, for good.
    fn base_goals(&self) -> Result<Vec<Goal>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) if !s.is_empty() => {
                let mut all: Vec<Goal> = serde_json::from_str(&s)
                    .map_err(|e| format!("saved goals are unreadable: {e}"))?;
                if crate::household::fill_item_ids(all.iter_mut().map(|g| &mut g.id)) {
                    let json = serde_json::to_string(&all).map_err(|e| e.to_string())?;
                    self.db.set_setting(KEY, &json).map_err(|e| e.to_string())?;
                }
                Ok(all)
            }
            _ => Ok(vec![]),
        }
    }

    /// The goals of the plan being viewed: the Base plan's, or an alternate's version of them.
    fn saved_goals(&self) -> Result<Vec<Goal>, String> {
        let base = self.base_goals()?;
        let Some(plan) = self.active_plan()? else {
            return Ok(base);
        };
        match self.plan_setting(Some(plan), KEY)? {
            Some(v) => {
                serde_json::from_value(v).map_err(|e| format!("saved goals are unreadable: {e}"))
            }
            None => Ok(base),
        }
    }

    /// The account links a saved goal has (none for a new name).
    pub(crate) fn goal_links(&self, name: &str) -> Result<Vec<GoalLink>, String> {
        Ok(self
            .saved_goals()?
            .into_iter()
            .find(|g| g.name.eq_ignore_ascii_case(name.trim()))
            .map(|g| g.links)
            .unwrap_or_default())
    }

    /// Save the goals into the plan being viewed. An alternate keeps only how its goals differ
    /// from the Base plan's.
    fn write_goals(&self, g: &[Goal]) -> Result<(), String> {
        match self.active_plan()? {
            Some(plan) => {
                let v = serde_json::to_value(g).map_err(|e| e.to_string())?;
                self.save_plan_setting(plan, KEY, &v)
            }
            None => {
                let json = serde_json::to_string(g).map_err(|e| e.to_string())?;
                self.db.set_setting(KEY, &json).map_err(|e| e.to_string())
            }
        }
    }

    /// Add a goal, or replace the one with the same name.
    pub fn set_goal(&self, goal: Goal) -> Result<(), String> {
        self.require_edit()?;
        let name = goal.name.trim().to_string();
        if name.is_empty() || name.len() > 60 {
            return Err("Give the goal a short name.".into());
        }
        if !(1..=MAX_CENTS).contains(&goal.target_cents) {
            return Err("The target must be more than zero.".into());
        }
        if !(0..=MAX_CENTS).contains(&goal.saved_cents) {
            return Err("What's saved so far can't be negative.".into());
        }
        parse_day(&goal.by_date).map_err(|_| "Enter the date as YYYY-MM-DD.".to_string())?;
        let accounts: Vec<i64> = self.accounts()?.iter().map(|a| a.id).collect();
        for l in &goal.links {
            if !accounts.contains(&l.account_id) {
                return Err("That account no longer exists.".into());
            }
            if l.cents.is_some_and(|c| !(1..=MAX_CENTS).contains(&c)) {
                return Err("A set amount must be more than zero.".into());
            }
        }
        let mut all = self.saved_goals()?;
        let mut g = Goal {
            name: name.clone(),
            ..goal
        };
        match all.iter_mut().find(|x| x.name.eq_ignore_ascii_case(&name)) {
            Some(existing) => {
                g.id = existing.id.clone();
                *existing = g
            }
            None => {
                if all.len() >= MAX_GOALS {
                    return Err("That is more goals than Golden can track (30).".into());
                }
                all.push(g);
            }
        }
        crate::household::fill_item_ids(all.iter_mut().map(|g| &mut g.id));
        self.write_goals(&all)
    }

    pub fn remove_goal(&self, name: &str) -> Result<(), String> {
        self.require_edit()?;
        let mut all = self.saved_goals()?;
        let before = all.len();
        all.retain(|g| !g.name.eq_ignore_ascii_case(name));
        if all.len() == before {
            return Err("No such goal.".into());
        }
        self.write_goals(&all)
    }

    /// Goals soonest first, each with what it needs per month.
    pub fn goals(&self) -> Result<Vec<GoalRow>, String> {
        let today = (self.clock)();
        let this_month = today.with_day(1).expect("day 1");
        // What was kept per month over the three completed months before this one.
        let idx = this_month.year() * 12 + this_month.month0() as i32 - 3;
        let from = NaiveDate::from_ymd_opt(idx.div_euclid(12), idx.rem_euclid(12) as u32 + 1, 1)
            .expect("valid");
        let rows = self.cash_flow(from, this_month.pred_opt().expect("day"), "month")?;
        let active: Vec<_> = rows.iter().skip_while(|r| r.count == 0).collect();
        let typical = (!active.is_empty())
            .then(|| active.iter().map(|r| r.net_cents).sum::<i64>() / active.len() as i64);

        // Linked accounts fill goals from their balance. Each dollar counts once: goals take
        // from an account in the order they were added (set amounts as asked, a whole-balance
        // link whatever is left), so two goals never count the same money.
        let accounts = self.accounts()?;
        let mut left_in: std::collections::HashMap<i64, i64> = accounts
            .iter()
            .map(|a| (a.id, a.balance_cents.max(0)))
            .collect();
        let names: std::collections::HashMap<i64, String> =
            accounts.iter().map(|a| (a.id, a.name.clone())).collect();
        let goals: Vec<Goal> = self
            .saved_goals()?
            .into_iter()
            .map(|mut g| {
                if !g.links.is_empty() {
                    let mut got = 0;
                    for l in &g.links {
                        let rest = left_in.entry(l.account_id).or_insert(0);
                        let take = l.cents.unwrap_or(*rest).min(*rest);
                        *rest -= take;
                        got += take;
                    }
                    g.saved_cents = got;
                }
                g
            })
            .collect();
        let mut out: Vec<GoalRow> = goals
            .into_iter()
            .map(|g| {
                let due = parse_day(&g.by_date).unwrap_or(today);
                let left = (g.target_cents - g.saved_cents).max(0);
                let months = if due > today {
                    months_between(today, due).max(1)
                } else {
                    0
                };
                let needed = if months > 0 {
                    (left + months - 1) / months
                } else {
                    left
                };
                let status = if left == 0 {
                    "done"
                } else if months == 0 {
                    "past_due"
                } else {
                    match typical {
                        None => "unknown",
                        Some(t) if t >= needed => "on_track",
                        Some(_) => "behind",
                    }
                };
                let linked_accounts = g
                    .links
                    .iter()
                    .filter_map(|l| names.get(&l.account_id).cloned())
                    .collect();
                GoalRow {
                    id: g.id.clone(),
                    linked_accounts,
                    links: g.links.clone(),
                    percent: (g.saved_cents * 100 / g.target_cents).clamp(0, 100),
                    name: g.name,
                    target_cents: g.target_cents,
                    saved_cents: g.saved_cents,
                    by_date: g.by_date,
                    months_left: months,
                    monthly_needed_cents: needed,
                    status: status.into(),
                    typical_monthly_cents: typical,
                }
            })
            .collect();
        out.sort_by(|a, b| a.by_date.cmp(&b.by_date).then(a.name.cmp(&b.name)));
        Ok(out)
    }
}
