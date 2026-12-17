//! Goals: saving up for something, or paying a debt down. Each has a target, an optional date,
//! what's already done, and what that asks of each month.
//!
//! A goal's pace is the monthly amount planned for it, or for a debt its minimum payment, or
//! else what the household actually kept per month over the last three completed months. From
//! the pace comes a projected finish month and whether that is ahead of the date, on it, or at
//! risk. Nothing is reserved or moved; this is arithmetic on the person's own numbers.
use crate::{parse_day, App};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

const KEY: &str = "goals";
const MAX_GOALS: usize = 30;
const MAX_CENTS: i64 = 100_000_000_000;
/// A picture the person picked is kept small (it is stored with the goals).
const MAX_IMAGE: usize = 300_000;

pub const SAVE: &str = "save";
pub const PAY_DOWN: &str = "pay_down";

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_save(k: &str) -> bool {
    k.is_empty() || k == SAVE
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// To save up: the amount to reach. To pay down: the amount of the debt to pay off.
    pub target_cents: i64,
    pub saved_cents: i64,
    /// YYYY-MM-DD, or empty for no target date.
    #[serde(default)]
    pub by_date: String,
    /// Accounts whose balance fills this goal; with any, `saved_cents` is worked out from them.
    /// A pay-down goal has exactly one: the debt it pays off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<GoalLink>,
    /// "save" (the default) or "pay_down".
    #[serde(default, skip_serializing_if = "is_save")]
    pub kind: String,
    /// A built-in picture's name (such as "trip"), or a small data: URL the person picked.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// What the person plans to put towards it each month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_cents: Option<i64>,
    /// When off, money taken out of a linked account after the goal started doesn't lower it.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub spending_reduces: bool,
    /// What the debt owed when a pay-down goal began; filled in on save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_cents: Option<i64>,
    /// YYYY-MM-DD the goal began; filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub started: String,
}

impl Default for Goal {
    fn default() -> Self {
        Goal {
            id: String::new(),
            name: String::new(),
            target_cents: 0,
            saved_cents: 0,
            by_date: String::new(),
            links: vec![],
            kind: String::new(),
            image: String::new(),
            monthly_cents: None,
            spending_reduces: true,
            start_cents: None,
            started: String::new(),
        }
    }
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
    /// "save" or "pay_down".
    pub kind: String,
    pub image: String,
    /// Whole months from today to the date (0 once it has passed or with no date).
    pub months_left: i64,
    /// What reaching the date asks per month (with no date, what is left).
    pub monthly_needed_cents: i64,
    /// 0 to 100, rounded down.
    pub percent: i64,
    /// Can pass 100 once a goal is overshot ("210% of $10,000").
    pub percent_raw: i64,
    /// done, ahead, on_track, behind (at risk), past_due, no_date (no date, no pace) or
    /// unknown (a date but nothing to measure a pace with).
    pub status: String,
    /// The planned monthly amount, as saved.
    pub monthly_cents: Option<i64>,
    /// The monthly pace used for the projection, and where it came from: planned, minimum
    /// (a debt's minimum payment) or typical (what the household kept).
    pub pace_cents: Option<i64>,
    pub pace_from: Option<String>,
    /// YYYY-MM the goal should be reached at that pace.
    pub projected: Option<String>,
    /// Months the projection beats the date by (negative: late).
    pub months_ahead: Option<i64>,
    pub spending_reduces: bool,
    /// What lines linked by a rule add (or take away), and how many there are.
    pub rule_cents: i64,
    pub rule_lines: i64,
    /// A pay-down goal: what the debt owes now, and owed when the goal began.
    pub owed_cents: Option<i64>,
    pub start_cents: Option<i64>,
    pub started: String,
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
        let mut goal = goal;
        if is_save(&goal.kind) {
            goal.kind = String::new();
        } else if goal.kind != PAY_DOWN {
            return Err("A goal saves up or pays down.".into());
        }
        if !(0..=MAX_CENTS).contains(&goal.saved_cents) {
            return Err("What's saved so far can't be negative.".into());
        }
        if !goal.by_date.trim().is_empty() {
            parse_day(goal.by_date.trim())
                .map_err(|_| "Enter the date as YYYY-MM-DD.".to_string())?;
        }
        goal.by_date = goal.by_date.trim().to_string();
        if goal
            .monthly_cents
            .is_some_and(|c| !(0..=MAX_CENTS).contains(&c))
        {
            return Err("The monthly amount can't be negative.".into());
        }
        if goal.monthly_cents == Some(0) {
            goal.monthly_cents = None;
        }
        if goal.image.len() > MAX_IMAGE {
            return Err("That picture is too large; pick a smaller one.".into());
        }
        if !goal.image.is_empty()
            && !goal.image.starts_with("data:image/")
            && !goal
                .image
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("That picture can't be used.".into());
        }
        let accounts = self.accounts()?;
        for l in &goal.links {
            if !accounts.iter().any(|a| a.id == l.account_id) {
                return Err("That account no longer exists.".into());
            }
            if l.cents.is_some_and(|c| !(1..=MAX_CENTS).contains(&c)) {
                return Err("A set amount must be more than zero.".into());
            }
        }
        let mut all = self.saved_goals()?;
        let existing = all
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(&name))
            .cloned();
        if goal.started.is_empty() {
            goal.started = existing
                .as_ref()
                .map(|e| e.started.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| (self.clock)().format("%Y-%m-%d").to_string());
        }
        if goal.kind == PAY_DOWN {
            let [link] = goal.links.as_slice() else {
                return Err("Pick the card or loan this goal pays down.".into());
            };
            let link = link.clone();
            let debt = accounts
                .iter()
                .find(|a| a.id == link.account_id)
                .expect("checked above");
            let owed = (-debt.balance_cents).max(0);
            if !crate::balance::is_debt_kind(&debt.kind) && debt.balance_cents >= 0 {
                return Err("Pick a card or loan you owe money on.".into());
            }
            goal.links = vec![GoalLink {
                account_id: link.account_id,
                cents: None,
            }];
            // The starting point stays put when the same debt is edited later.
            let same_debt = existing
                .as_ref()
                .filter(|e| e.links.first().map(|l| l.account_id) == Some(link.account_id));
            if goal.start_cents.is_none() {
                goal.start_cents = same_debt.and_then(|e| e.start_cents).or(Some(owed));
            }
            let start = goal.start_cents.unwrap_or(owed);
            if !(1..=MAX_CENTS).contains(&start) {
                return Err("That debt is already paid off.".into());
            }
            if goal.target_cents <= 0 {
                goal.target_cents = start;
            }
            goal.saved_cents = 0;
        } else {
            goal.start_cents = None;
        }
        if !(1..=MAX_CENTS).contains(&goal.target_cents) {
            return Err("The target must be more than zero.".into());
        }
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
        // link whatever is left), so two goals never count the same money. Pay-down goals
        // measure a debt instead and take nothing.
        let accounts = self.accounts()?;
        let mut left_in: std::collections::HashMap<i64, i64> = accounts
            .iter()
            .map(|a| (a.id, a.balance_cents.max(0)))
            .collect();
        let owed_in: std::collections::HashMap<i64, i64> = accounts
            .iter()
            .map(|a| (a.id, (-a.balance_cents).max(0)))
            .collect();
        let names: std::collections::HashMap<i64, String> =
            accounts.iter().map(|a| (a.id, a.name.clone())).collect();
        let terms = self.saved_terms().unwrap_or_default();
        let saved = self.saved_goals()?;
        // Money taken out of linked accounts since a goal began, for goals where spending
        // doesn't count against progress.
        let oldest_start = saved
            .iter()
            .filter(|g| is_save(&g.kind) && !g.spending_reduces && !g.links.is_empty())
            .filter_map(|g| parse_day(&g.started).ok())
            .min();
        let lines = match oldest_start {
            Some(from) if from <= today => self
                .db
                .txns_between(from, today)
                .map_err(|e| e.to_string())?,
            _ => vec![],
        };
        let linked = self.rule_linked_lines()?;
        let mut out: Vec<GoalRow> = saved
            .into_iter()
            .map(|mut g| {
                let pay_down = g.kind == PAY_DOWN;
                let mut owed = None;
                if pay_down {
                    let now = g
                        .links
                        .first()
                        .and_then(|l| owed_in.get(&l.account_id).copied())
                        .unwrap_or(0);
                    owed = Some(now);
                    g.saved_cents = (g.start_cents.unwrap_or(now) - now).max(0);
                } else if !g.links.is_empty() {
                    let mut got = 0;
                    for l in &g.links {
                        let rest = left_in.entry(l.account_id).or_insert(0);
                        let take = l.cents.unwrap_or(*rest).min(*rest);
                        *rest -= take;
                        got += take;
                    }
                    if !g.spending_reduces {
                        if let Ok(from) = parse_day(&g.started) {
                            let ids: Vec<i64> = g.links.iter().map(|l| l.account_id).collect();
                            got += lines
                                .iter()
                                .filter(|t| t.day >= from && ids.contains(&t.account.0))
                                .map(|t| (-t.amount.cents()).max(0))
                                .sum::<i64>();
                        }
                    }
                    g.saved_cents = got;
                }
                // Lines a rule counts toward this goal, unless their account already fills it.
                let (mut rule_cents, mut rule_lines) = (0, 0);
                if !pay_down && !g.id.is_empty() {
                    let own: Vec<i64> = g.links.iter().map(|l| l.account_id).collect();
                    let mine: Vec<&RuleLine> = linked
                        .iter()
                        .filter(|l| l.goal.eq_ignore_ascii_case(&g.id) && !own.contains(&l.account))
                        .collect();
                    rule_lines = mine.len() as i64;
                    rule_cents = contribution(&mine, g.spending_reduces);
                    g.saved_cents = (g.saved_cents + rule_cents).max(0);
                }
                let due = (!g.by_date.is_empty())
                    .then(|| parse_day(&g.by_date).ok())
                    .flatten();
                let left = (g.target_cents - g.saved_cents).max(0);
                let months = match due {
                    Some(d) if d > today => months_between(today, d).max(1),
                    _ => 0,
                };
                let needed = if months > 0 {
                    (left + months - 1) / months
                } else {
                    left
                };
                let debt_min = pay_down
                    .then(|| g.links.first().and_then(|l| names.get(&l.account_id)))
                    .flatten()
                    .and_then(|n| terms.get(n))
                    .map(|t| t.min_cents)
                    .filter(|&c| c > 0);
                let (pace, from) = match (g.monthly_cents.filter(|&c| c > 0), debt_min, typical) {
                    (Some(p), _, _) => (Some(p), Some("planned")),
                    (None, Some(m), _) => (Some(m), Some("minimum")),
                    (None, None, Some(t)) if t > 0 => (Some(t), Some("typical")),
                    _ => (None, None),
                };
                let to_finish = pace.map(|p| (left + p - 1) / p);
                let projected = to_finish.map(|n| {
                    let i = this_month.year() * 12 + this_month.month0() as i32 + n as i32;
                    format!("{:04}-{:02}", i.div_euclid(12), i.rem_euclid(12) + 1)
                });
                let months_ahead = match (due, to_finish) {
                    (Some(_), Some(n)) if months > 0 => Some(months - n),
                    _ => None,
                };
                let status = if left == 0 {
                    "done"
                } else if due.is_some() && months == 0 {
                    "past_due"
                } else if due.is_none() {
                    "no_date"
                } else {
                    match months_ahead {
                        None => "unknown",
                        Some(a) if a >= 1 => "ahead",
                        Some(0) => "on_track",
                        Some(_) => "behind",
                    }
                };
                let linked_accounts = g
                    .links
                    .iter()
                    .filter_map(|l| names.get(&l.account_id).cloned())
                    .collect();
                let raw = g.saved_cents.saturating_mul(100) / g.target_cents.max(1);
                GoalRow {
                    id: g.id.clone(),
                    linked_accounts,
                    links: g.links.clone(),
                    percent: raw.clamp(0, 100),
                    percent_raw: raw.max(0),
                    name: g.name,
                    target_cents: g.target_cents,
                    saved_cents: g.saved_cents,
                    by_date: g.by_date,
                    kind: if pay_down { PAY_DOWN } else { SAVE }.into(),
                    image: g.image,
                    months_left: months,
                    monthly_needed_cents: needed,
                    status: status.into(),
                    typical_monthly_cents: typical,
                    monthly_cents: g.monthly_cents,
                    pace_cents: pace,
                    pace_from: from.map(str::to_string),
                    projected,
                    months_ahead,
                    spending_reduces: g.spending_reduces,
                    rule_cents,
                    rule_lines,
                    owed_cents: owed,
                    start_cents: g.start_cents,
                    started: g.started,
                }
            })
            .collect();
        // Soonest first; goals with no date after the dated ones.
        out.sort_by(|a, b| {
            (a.by_date.is_empty(), &a.by_date, &a.name).cmp(&(
                b.by_date.is_empty(),
                &b.by_date,
                &b.name,
            ))
        });
        Ok(out)
    }
}

/// A line a rule counted toward a goal.
#[derive(Debug, Clone)]
pub(crate) struct RuleLine {
    pub goal: String,
    pub account: i64,
    pub day: NaiveDate,
    pub cents: i64,
    pub transfer: bool,
}

/// What a goal's rule-linked lines add up to. Money in counts; money moved out as a transfer
/// counts (it went toward the goal); spending lowers the goal when `spending_reduces`. Both
/// sides of one transfer (same amount, within five days) count once.
pub(crate) fn contribution(lines: &[&RuleLine], spending_reduces: bool) -> i64 {
    let mut used = vec![false; lines.len()];
    let mut total = 0;
    for i in 0..lines.len() {
        if used[i] {
            continue;
        }
        let l = lines[i];
        if l.transfer {
            // Its other side, if that is linked too.
            if let Some(j) = (0..lines.len()).find(|&j| {
                j != i
                    && !used[j]
                    && lines[j].transfer
                    && lines[j].cents == -l.cents
                    && (lines[j].day - l.day).num_days().abs() <= 5
            }) {
                used[j] = true;
            }
            total += l.cents.abs();
        } else if l.cents > 0 || spending_reduces {
            // Money in adds; spending takes away when it counts against the goal.
            total += l.cents;
        }
        used[i] = true;
    }
    total
}

impl App {
    /// Every line a rule has counted toward a goal.
    pub(crate) fn rule_linked_lines(&self) -> Result<Vec<RuleLine>, String> {
        let e = |e: fin_db::DbError| e.to_string();
        let extras = self.db.txn_extras().map_err(e)?;
        let goals: std::collections::HashMap<i64, String> = extras
            .into_iter()
            .filter_map(|(id, (_, tags))| {
                tags.split(',')
                    .map(|t| t.trim().to_lowercase())
                    .find_map(|t| {
                        t.strip_prefix(crate::smart_rules::GOAL_TAG)
                            .map(str::to_string)
                    })
                    .map(|g| (id, g))
            })
            .collect();
        if goals.is_empty() {
            return Ok(vec![]);
        }
        let netted: std::collections::HashSet<i64> =
            self.db.netted_ids().map_err(e)?.into_iter().collect();
        let lines = self
            .db
            .txns_between(crate::business::far_past(), crate::business::far_future())
            .map_err(e)?;
        Ok(lines
            .into_iter()
            .filter_map(|t| {
                goals.get(&t.id).map(|g| RuleLine {
                    goal: g.clone(),
                    account: t.account.0,
                    day: t.day,
                    cents: t.amount.cents(),
                    transfer: netted.contains(&t.id)
                        || t.category.as_deref() == Some(crate::transfers::CATEGORY),
                })
            })
            .collect())
    }
}
