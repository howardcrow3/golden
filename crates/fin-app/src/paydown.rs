//! Pay down: every debt the household has, without having to set anything up, and how fast
//! they clear. Each debt shows its rate and monthly payment (typed in on Loans, or a typical
//! figure for its kind, marked as assumed), and the whole set is projected month by month
//! three ways: planned payments only, avalanche and snowball.
//!
//! With no debts at all, three example debts stand in so the screen shows how it works; the
//! result says so (`example`), and nothing about them is saved.
use crate::goals::PAY_DOWN;
use crate::App;
use chrono::Datelike;
use fin_plan::debt::{schedule, Debt, PlanMode, ScheduleMonth};
use serde::{Deserialize, Serialize};

const KEY: &str = "paydown";
const MAX_EXTRA: i64 = 100_000_000;

/// What the person chose on the Pay down tab.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PayDownSettings {
    /// Account ids left out of the plan.
    pub excluded: Vec<i64>,
    /// planned, avalanche or snowball.
    pub mode: String,
    /// Paid on top of every debt's payment each month.
    pub extra_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PayDownDebt {
    /// 0 for an example debt.
    pub account_id: i64,
    pub name: String,
    /// Mortgage, Line of credit, Credit card, Student loan, Auto loan or Loan.
    pub group: String,
    pub balance_cents: i64,
    pub apr_bp: i64,
    pub payment_cents: i64,
    /// True when the rate and payment are typical figures, not the person's own.
    pub assumed: bool,
    pub excluded: bool,
    /// YYYY-MM the debt reaches zero under the chosen way of paying.
    pub paid_off: Option<String>,
    /// The pay-down goal for this debt, when the person gave it one.
    pub goal: Option<String>,
    pub image: String,
    /// A pay-down goal's target date, if any (YYYY-MM-DD).
    pub by_date: String,
    /// What was owed when paying it down began: the goal's starting amount, else the most this
    /// account has owed since Golden has known it. Never less than the balance now.
    pub start_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PayDownWay {
    pub mode: String,
    pub feasible: bool,
    pub months: u32,
    /// YYYY-MM the last debt clears.
    pub debt_free: Option<String>,
    pub interest_cents: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PayDownPoint {
    /// YYYY-MM.
    pub month: String,
    /// What each included debt owes at the end of the month, in `included` order.
    pub balances: Vec<i64>,
    pub interest_cents: i64,
    pub principal_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PayDown {
    /// True when these are example debts because none are known yet.
    pub example: bool,
    pub debts: Vec<PayDownDebt>,
    /// Names of the debts in the plan, in the order `timeline` balances are given.
    pub included: Vec<String>,
    /// What the included debts owe now.
    pub principal_cents: i64,
    pub mode: String,
    pub extra_cents: i64,
    /// Planned, avalanche and snowball, in that order.
    pub ways: Vec<PayDownWay>,
    /// Month by month for the chosen way, starting with this month as it stands.
    pub timeline: Vec<PayDownPoint>,
}

/// The heading a debt is listed under.
pub fn debt_group(label: &str, name: &str, kind: &str) -> &'static str {
    let all = format!("{label} {name}").to_ascii_lowercase();
    if all.contains("mortgage") {
        "Mortgage"
    } else if all.contains("heloc") || all.contains("line of credit") || all.contains("equity") {
        "Line of credit"
    } else if all.contains("student") {
        "Student loan"
    } else if all.contains("auto") || all.contains("car loan") || all.contains("vehicle") {
        "Auto loan"
    } else if label == "Credit card"
        || kind.eq_ignore_ascii_case("credit")
        || all.contains("card")
        || all.contains("visa")
        || all.contains("mastercard")
        || all.contains("amex")
    {
        "Credit card"
    } else {
        "Loan"
    }
}

/// A typical yearly rate and repayment term (months; 0 for a card) for a kind of debt.
fn typical(group: &str, label: &str) -> (i64, i64) {
    match (group, label) {
        ("Mortgage", _) => (650, 360),
        ("Line of credit", _) => (850, 120),
        ("Student loan", _) => (650, 120),
        ("Auto loan", _) => (750, 60),
        ("Credit card", _) => (2_200, 0),
        (_, "Medical debt") => (0, 24),
        (_, "Family loan") => (0, 60),
        _ => (1_200, 48),
    }
}

/// The level monthly payment that clears `bal` in `months` at `apr_bp`.
pub fn amortized(bal: i64, apr_bp: i64, months: i64) -> i64 {
    if months <= 0 {
        return bal;
    }
    if apr_bp == 0 {
        return (bal + months - 1) / months;
    }
    let r = apr_bp as f64 / 120_000.0;
    let p = bal as f64 * r / (1.0 - (1.0 + r).powi(-(months as i32)));
    p.ceil() as i64
}

/// What a card asks for each month: 3% of the balance, at least $25.
fn card_minimum(bal: i64) -> i64 {
    (bal * 3 / 100).max(2_500).min(bal)
}

fn month_key(base: chrono::NaiveDate, ahead: u32) -> String {
    let i = base.year() * 12 + base.month0() as i32 + ahead as i32;
    format!("{:04}-{:02}", i.div_euclid(12), i.rem_euclid(12) + 1)
}

fn mode_of(s: &str) -> (PlanMode, &'static str) {
    match s {
        "avalanche" => (PlanMode::Avalanche, "avalanche"),
        "snowball" => (PlanMode::Snowball, "snowball"),
        _ => (PlanMode::Planned, "planned"),
    }
}

impl App {
    /// The most each account has owed (as a positive amount), walking its lines from the
    /// opening balance. Accounts that never owed anything are left out.
    fn peak_owed(&self) -> Result<std::collections::HashMap<i64, i64>, String> {
        use std::collections::HashMap;
        let mut running: HashMap<i64, i64> = self
            .db
            .openings()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, c)| (id.0, c))
            .collect();
        let mut txns = self
            .db
            .txns_between(
                chrono::NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid"),
                chrono::NaiveDate::from_ymd_opt(2200, 1, 1).expect("valid"),
            )
            .map_err(|e| e.to_string())?;
        txns.sort_by_key(|t| (t.day, t.id));
        let mut peak: HashMap<i64, i64> = HashMap::new();
        for (&id, &c) in &running {
            if c < 0 {
                peak.insert(id, -c);
            }
        }
        for t in txns {
            let r = running.entry(t.account.0).or_insert(0);
            *r += t.amount.cents();
            if *r < 0 {
                let p = peak.entry(t.account.0).or_insert(0);
                *p = (*p).max(-*r);
            }
        }
        Ok(peak)
    }

    pub fn pay_down_settings(&self) -> Result<PayDownSettings, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) if !s.is_empty() => serde_json::from_str(&s)
                .map_err(|e| format!("pay-down settings are unreadable: {e}")),
            _ => Ok(PayDownSettings::default()),
        }
    }

    /// Choose how to pay, what extra goes on top, and which debts are left out.
    pub fn set_pay_down_settings(&self, s: PayDownSettings) -> Result<(), String> {
        self.require_edit()?;
        if !(0..=MAX_EXTRA).contains(&s.extra_cents) {
            return Err("The extra payment must be zero or more.".into());
        }
        let s = PayDownSettings {
            mode: mode_of(&s.mode).1.to_string(),
            ..s
        };
        let json = serde_json::to_string(&s).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &json).map_err(|e| e.to_string())
    }

    /// Every debt and how it clears. `mode` and `extra_cents` override the saved choice when
    /// given, to try another way without saving it.
    pub fn pay_down(
        &self,
        mode: Option<String>,
        extra_cents: Option<i64>,
    ) -> Result<PayDown, String> {
        let settings = self.pay_down_settings()?;
        let (mode, mode_name) = mode_of(mode.as_deref().unwrap_or(&settings.mode));
        let extra = extra_cents.unwrap_or(settings.extra_cents);
        if !(0..=MAX_EXTRA).contains(&extra) {
            return Err("The extra payment must be zero or more.".into());
        }
        let terms = self.saved_terms()?;
        let labels = self.db.account_institutions().map_err(|e| e.to_string())?;
        let goals = self.goals()?;
        let peaks = self.peak_owed()?;
        let mut debts: Vec<PayDownDebt> = vec![];
        for a in self.accounts()? {
            let label = labels.get(&a.id).cloned().unwrap_or_default();
            let kind = if crate::add_accounts::is_kind_label(&label) {
                label.as_str()
            } else {
                a.kind.as_str()
            };
            if !crate::balance::is_debt_kind(kind) || a.balance_cents >= 0 {
                continue;
            }
            let bal = -a.balance_cents;
            let group = debt_group(&label, &a.name, &a.kind);
            let goal = goals.iter().find(|g| {
                g.kind == PAY_DOWN && g.links.first().is_some_and(|l| l.account_id == a.id)
            });
            let (apr, payment, assumed) = match terms.get(&a.name) {
                Some(t) if t.min_cents > 0 => (t.apr_bp, t.min_cents, false),
                Some(t) => {
                    let (_, term) = typical(group, &label);
                    let months = t.term_months.unwrap_or(term);
                    let p = if months > 0 {
                        amortized(bal, t.apr_bp, months)
                    } else {
                        card_minimum(bal)
                    };
                    (t.apr_bp, p, true)
                }
                None => {
                    let (apr, term) = typical(group, &label);
                    let p = if term > 0 {
                        amortized(bal, apr, term)
                    } else {
                        card_minimum(bal)
                    };
                    (apr, p, true)
                }
            };
            // A goal's planned monthly amount, when more than the minimum, is what gets paid.
            let payment = goal
                .and_then(|g| g.monthly_cents)
                .filter(|&m| m > payment)
                .unwrap_or(payment);
            debts.push(PayDownDebt {
                account_id: a.id,
                excluded: settings.excluded.contains(&a.id),
                name: a.name.clone(),
                group: group.into(),
                balance_cents: bal,
                apr_bp: apr,
                payment_cents: payment,
                assumed,
                paid_off: None,
                goal: goal.map(|g| g.name.clone()),
                image: goal.map(|g| g.image.clone()).unwrap_or_default(),
                by_date: goal.map(|g| g.by_date.clone()).unwrap_or_default(),
                start_cents: goal
                    .and_then(|g| g.start_cents)
                    .filter(|&c| c > 0)
                    .or_else(|| peaks.get(&a.id).copied())
                    .unwrap_or(bal)
                    .max(bal),
            });
        }
        let example = debts.is_empty();
        if example {
            for (name, group, bal, apr, pay, start) in [
                (
                    "Example card",
                    "Credit card",
                    420_000,
                    2_299,
                    12_600,
                    640_000,
                ),
                (
                    "Example car loan",
                    "Auto loan",
                    1_480_000,
                    690,
                    38_900,
                    3_200_000,
                ),
                (
                    "Example student loan",
                    "Student loan",
                    2_150_000,
                    550,
                    24_500,
                    2_600_000,
                ),
            ] {
                debts.push(PayDownDebt {
                    account_id: 0,
                    name: name.into(),
                    group: group.into(),
                    balance_cents: bal,
                    apr_bp: apr,
                    payment_cents: pay,
                    assumed: true,
                    excluded: false,
                    paid_off: None,
                    goal: None,
                    image: String::new(),
                    by_date: String::new(),
                    start_cents: start,
                });
            }
        }
        let inputs: Vec<Debt> = debts
            .iter()
            .filter(|d| !d.excluded)
            .map(|d| Debt {
                name: d.name.clone(),
                balance_cents: d.balance_cents,
                apr_bp: d.apr_bp,
                min_cents: d.payment_cents,
            })
            .collect();
        let today = (self.clock)();
        let base = today.with_day(1).expect("day 1");
        let mut ways = vec![];
        let mut chosen: Vec<ScheduleMonth> = vec![];
        let mut order = vec![];
        for (m, name) in [
            (PlanMode::Planned, "planned"),
            (PlanMode::Avalanche, "avalanche"),
            (PlanMode::Snowball, "snowball"),
        ] {
            let (p, months) = schedule(&inputs, extra, m).map_err(|e| e.to_string())?;
            ways.push(PayDownWay {
                mode: name.into(),
                feasible: p.feasible,
                months: p.months,
                debt_free: (p.feasible && !inputs.is_empty()).then(|| month_key(base, p.months)),
                interest_cents: p.total_interest_cents,
                total_cents: p.total_paid_cents,
            });
            if m == mode {
                chosen = months;
                order = p.order;
            }
        }
        for d in debts.iter_mut().filter(|d| !d.excluded) {
            d.paid_off = order
                .iter()
                .find(|o| o.name == d.name)
                .map(|o| month_key(base, o.month));
        }
        let mut timeline = vec![PayDownPoint {
            month: month_key(base, 0),
            balances: inputs.iter().map(|d| d.balance_cents).collect(),
            interest_cents: 0,
            principal_cents: 0,
        }];
        timeline.extend(chosen.into_iter().map(|m| PayDownPoint {
            month: month_key(base, m.month),
            balances: m.balances,
            interest_cents: m.interest_cents,
            principal_cents: m.principal_cents,
        }));
        Ok(PayDown {
            example,
            principal_cents: inputs.iter().map(|d| d.balance_cents).sum(),
            included: inputs.into_iter().map(|d| d.name).collect(),
            debts,
            mode: mode_name.into(),
            extra_cents: extra,
            ways,
            timeline,
        })
    }
}
