//! Student loans in the plan: the household's loans, the payments each repayment plan asks for
//! year by year, forgiveness (PSLF tax-free, income-driven forgiveness taxed), and a side-by-side
//! of the plans a loan could use. Rules and sources are in `fin_plan::student_loan`.
use crate::household::Household;
use crate::App;
use chrono::{Datelike, NaiveDate};
use fin_core::Money;
use fin_plan::projection::{IncomeStream, OneTimeCost};
use fin_plan::student_loan::{
    simulate, LoanSchedule, RepaymentPlan, StudentLoan, YearIncome, RATE_2026_UNDERGRAD_BP,
};
use serde::{Deserialize, Serialize};

/// One student loan (or a group of them repaid together), as saved in the household.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentLoanRow {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// Whose loan it is (index into `people`).
    #[serde(default)]
    pub person: usize,
    pub balance_cents: i64,
    /// Yearly rate in hundredths of a percent; missing means the 2026-27 undergraduate rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_bp: Option<i32>,
    /// standard, tiered_standard, graduated, extended, ibr, ibr_old, paye, icr, rap or private.
    #[serde(default = "default_plan")]
    pub plan: String,
    /// The monthly payment made now, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub months_left: Option<u32>,
    /// First year of repayment, when it hasn't started (in school, deferment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repay_from: Option<i32>,
    /// Working toward Public Service Loan Forgiveness.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pslf: bool,
    /// Last year of qualifying public-service work; missing means until forgiven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pslf_until: Option<i32>,
    /// Qualifying PSLF payments already made.
    #[serde(default)]
    pub pslf_done: u32,
    /// Payments already made toward income-driven forgiveness.
    #[serde(default)]
    pub idr_done: u32,
    /// Extra paid each month on top of what the plan asks.
    #[serde(default)]
    pub extra_cents: i64,
    /// The household's spending figure already includes this payment: the plan then counts only
    /// changes to it (and the money freed when it ends).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_spending: bool,
    /// The debt on the balance sheet this loan came from, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

fn default_plan() -> String {
    "standard".into()
}

pub const PLAN_KEYS: [&str; 10] = [
    "standard",
    "tiered_standard",
    "graduated",
    "extended",
    "ibr",
    "ibr_old",
    "paye",
    "icr",
    "rap",
    "private",
];

pub fn plan_of(key: &str) -> Option<RepaymentPlan> {
    serde_json::from_value(serde_json::Value::String(key.to_string())).ok()
}

impl StudentLoanRow {
    pub(crate) fn check(&self, people: usize, today: NaiveDate) -> Result<(), String> {
        let name = if self.name.trim().is_empty() {
            "A student loan"
        } else {
            self.name.trim()
        };
        if self.person >= people.max(1) {
            return Err(format!("{name}: choose whose loan it is."));
        }
        if self.balance_cents < 0
            || self.extra_cents < 0
            || self.payment_cents.is_some_and(|p| p < 0)
        {
            return Err(format!("{name}: amounts cannot be negative."));
        }
        if self.rate_bp.is_some_and(|r| !(0..=3_000).contains(&r)) {
            return Err(format!("{name}: the rate should be from 0% to 30%."));
        }
        if plan_of(&self.plan).is_none() {
            return Err(format!("{name}: choose a repayment plan from the list."));
        }
        if self.months_left.is_some_and(|m| m == 0 || m > 600) {
            return Err(format!("{name}: months left should be from 1 to 600."));
        }
        if self.pslf_done > 120 || self.idr_done > 360 {
            return Err(format!(
                "{name}: payments made so far should be at most 120 for PSLF and 360 otherwise."
            ));
        }
        for y in [self.repay_from, self.pslf_until].into_iter().flatten() {
            if y < today.year() - 50 || y > today.year() + 30 {
                return Err(format!(
                    "{name}: pick a year near now, like {}.",
                    today.year() + 2
                ));
            }
        }
        Ok(())
    }

    pub fn to_engine(&self) -> StudentLoan {
        StudentLoan {
            balance: Money::from_cents(self.balance_cents),
            rate: self.rate_bp.unwrap_or(RATE_2026_UNDERGRAD_BP) as f64 / 10_000.0,
            plan: plan_of(&self.plan).unwrap_or_default(),
            payment: self.payment_cents.map(Money::from_cents),
            months_left: self.months_left,
            repay_from: self.repay_from,
            pslf: self.pslf,
            pslf_until: self.pslf_until,
            pslf_done: self.pslf_done,
            idr_done: self.idr_done,
            extra: Money::from_cents(self.extra_cents),
        }
    }
}

/// The income a loan's payment is figured on in `year`: the borrower's pay (the household's
/// on a joint return), less pre-tax saving; the family is the adults counted plus dependents.
fn income_for(h: &Household, borrower: usize, streams: &[IncomeStream], year: i32) -> YearIncome {
    let joint = h.filing == "married_joint";
    let agi: i64 = streams
        .iter()
        .filter(|s| s.start_year <= year && year <= s.end_year)
        .filter(|s| joint || s.person == borrower)
        .map(|s| {
            (s.annual_gross - s.traditional_contribution - s.hsa)
                .cents()
                .max(0)
        })
        .sum();
    let dependents = h
        .children
        .iter()
        .filter(|c| c.relation() == "dependent" || year - c.year_born() < 19)
        .filter(|c| year >= c.year_born())
        .count() as u32;
    let married = matches!(h.filing.as_str(), "married_joint" | "married_separate");
    let adults = if married { h.people.len().min(2) } else { 1 } as u32;
    YearIncome {
        agi: Money::from_cents(agi),
        family_size: adults + dependents,
        dependents,
    }
}

/// Each loan's schedule from `first` to `last`.
pub(crate) fn schedules(
    h: &Household,
    streams: &[IncomeStream],
    first: i32,
    last: i32,
) -> Vec<LoanSchedule> {
    h.student_loans
        .iter()
        .map(|l| {
            simulate(&l.to_engine(), first, last, &|y| {
                income_for(h, l.person, streams, y)
            })
        })
        .collect()
}

/// What the loans add to the plan: yearly payments as costs, and forgiven amounts that are
/// taxed as income (a stream of income that is not cash, so an equal cost takes the cash back
/// out).
pub(crate) fn plan_flows(
    h: &Household,
    streams: &[IncomeStream],
    first: i32,
    last: i32,
) -> (Vec<OneTimeCost>, Vec<IncomeStream>) {
    let mut costs = vec![];
    let mut taxed = vec![];
    for (l, s) in h
        .student_loans
        .iter()
        .zip(schedules(h, streams, first, last))
    {
        // A payment already inside the spending figure: only the difference counts.
        let already = if l.in_spending {
            l.payment_cents.unwrap_or(s.first_monthly_cents) * 12
        } else {
            0
        };
        for y in &s.years {
            let delta = y.paid_cents - already;
            if delta != 0 {
                costs.push(OneTimeCost {
                    year: y.year,
                    amount: Money::from_cents(delta),
                });
            }
            if y.taxable_forgiven_cents > 0 {
                let m = Money::from_cents(y.taxable_forgiven_cents);
                taxed.push(IncomeStream {
                    label: format!("{} forgiven (taxable)", l.name.trim()),
                    person: l.person.min(h.people.len().saturating_sub(1)),
                    annual_gross: m,
                    start_year: y.year,
                    end_year: y.year,
                    traditional_contribution: Money::ZERO,
                    self_employed: false,
                    payroll_exempt: true,
                    pension: false,
                    public_pension: false,
                    military_pension: false,
                    employer_match: Money::ZERO,
                    hsa: Money::ZERO,
                });
                costs.push(OneTimeCost {
                    year: y.year,
                    amount: m,
                });
            }
        }
    }
    (costs, taxed)
}

/// One loan for the Student loans card.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoanView {
    pub id: String,
    pub name: String,
    pub plan: String,
    pub schedule: LoanSchedule,
    /// Every plan this loan could use, run the same way, for comparison.
    pub compare: Vec<PlanOption>,
    /// Rough federal (and state) tax on a taxable forgiveness, at a 22% rate plus 5%.
    pub tax_estimate_cents: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanOption {
    pub plan: String,
    pub first_monthly_cents: i64,
    pub total_paid_cents: i64,
    pub paid_off_year: Option<i32>,
    pub forgiven_year: Option<i32>,
    pub forgiven_by: Option<String>,
    pub forgiven_cents: i64,
    pub taxable_forgiven_cents: i64,
    /// Total paid plus the rough tax on a taxable forgiveness: the fair comparison.
    pub cost_cents: i64,
}

/// A debt on the balance sheet that looks like a student loan and isn't in the plan yet.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoanCandidate {
    pub name: String,
    pub balance_cents: i64,
    pub rate_bp: Option<i64>,
    pub payment_cents: Option<i64>,
    pub months_left: Option<i64>,
}

/// A rough rate for the tax on forgiven debt: the 22% federal bracket plus a typical state.
const FORGIVEN_TAX_RATE: f64 = 0.27;

fn option_of(plan: &str, s: &LoanSchedule) -> PlanOption {
    let tax = (s.taxable_forgiven_cents as f64 * FORGIVEN_TAX_RATE).round() as i64;
    PlanOption {
        plan: plan.to_string(),
        first_monthly_cents: s.first_monthly_cents,
        total_paid_cents: s.total_paid_cents,
        paid_off_year: s.paid_off_year,
        forgiven_year: s.forgiven_year,
        forgiven_by: s.forgiven_by.clone(),
        forgiven_cents: s.forgiven_cents,
        taxable_forgiven_cents: s.taxable_forgiven_cents,
        cost_cents: s.total_paid_cents + tax,
    }
}

impl App {
    /// The student loans in the plan being viewed, each with its schedule and every plan it
    /// could use side by side.
    pub fn student_loans_view(&self) -> Result<Vec<LoanView>, String> {
        let h = self.viewed_household()?;
        let today = (self.clock)();
        let input = h.plan_input(today)?;
        let first = today.year();
        let last = first + 40;
        // Income without the loans' own forgiveness counted as income.
        let streams: Vec<IncomeStream> = input
            .streams
            .iter()
            .filter(|s| !s.label.ends_with("forgiven (taxable)"))
            .cloned()
            .collect();
        let mut out = vec![];
        for (l, s) in h
            .student_loans
            .iter()
            .zip(schedules(&h, &streams, first, last))
        {
            let compare = PLAN_KEYS
                .iter()
                .filter(|k| **k != "private" || l.plan == "private")
                .map(|k| {
                    let mut e = l.to_engine();
                    e.plan = plan_of(k).unwrap_or_default();
                    // A payment typed for one plan doesn't carry to another.
                    if *k != l.plan {
                        e.payment = None;
                        e.months_left = None;
                    }
                    let run = simulate(&e, first, last, &|y| income_for(&h, l.person, &streams, y));
                    option_of(k, &run)
                })
                .collect();
            out.push(LoanView {
                id: l.id.clone(),
                name: l.name.clone(),
                plan: l.plan.clone(),
                tax_estimate_cents: (s.taxable_forgiven_cents as f64 * FORGIVEN_TAX_RATE).round()
                    as i64,
                schedule: s,
                compare,
            });
        }
        Ok(out)
    }

    /// Student loans on the balance sheet (added with Add a debt, or imported) that the plan
    /// doesn't have yet, with the rate and payment typed for them.
    pub fn student_loan_candidates(&self) -> Result<Vec<LoanCandidate>, String> {
        let h = self.viewed_household()?;
        let plan = self.debt_plan(0)?;
        let sheet = self.balance_sheet()?;
        Ok(sheet
            .debts
            .iter()
            .filter(|d| d.kind == "Student loan" || d.name.to_ascii_lowercase().contains("student"))
            .filter(|d| {
                !h.student_loans
                    .iter()
                    .any(|l| l.account.as_deref() == Some(d.name.as_str()))
            })
            .map(|d| {
                let t = plan.debts.iter().find(|r| r.name == d.name && r.has_terms);
                LoanCandidate {
                    name: d.name.clone(),
                    balance_cents: d.cents,
                    rate_bp: t.map(|t| t.apr_bp),
                    payment_cents: t.map(|t| t.min_cents).filter(|c| *c > 0),
                    months_left: t.and_then(|t| t.term_months),
                }
            })
            .collect())
    }
}
