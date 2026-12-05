//! Schedule C summary and quarterly estimated tax for the business side.
//!
//! Business income and spending for a year are grouped onto the Schedule C lines a tax
//! preparer fills in. Each category goes to a line by its name (Advertising to line 8, Meals to
//! line 24b and so on); anything unknown goes to line 27a Other, and the person can move a
//! category to another line. Meals count at 50%, as the IRS allows.
//!
//! The quarterly estimate takes the year's business profit so far, stretches it over the whole
//! year, and works out the extra tax the business adds on top of the household's wages:
//! self-employment tax, federal income tax (less the QBI deduction) and state income tax. It
//! shows the plan's typed business income beside it, so the person can pick the number they
//! trust. It reads only lines on the Business side, so nothing is counted twice: transfers
//! (owner draws) are on neither side, and split lines count only their business parts.
use crate::est_payments::{is_tax_payment_category, year_for};
use crate::household::{Household, StreamRow};
use crate::{App, CategoryRow};
use chrono::{Datelike, NaiveDate};
use fin_core::{Grain, Money, PeriodKey};
use fin_db::ledger::Metric;
use fin_db::sides::Side;
use fin_plan::tax::federal::qbi_deduction;
use fin_plan::tax::{FederalInput, FederalTaxYear, FilingStatus, StateTaxYear};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEDULE_C_MAP_KEY: &str = "schedule_c_map";
pub const PRIOR_YEAR_TAX_KEY: &str = "prior_year_tax";

/// Schedule C expense lines: code, name, and the share that is deductible (in percent).
pub const LINES: [(&str, &str, i64); 17] = [
    ("8", "Advertising", 100),
    ("9", "Car and truck expenses", 100),
    ("10", "Commissions and fees", 100),
    ("11", "Contract labor", 100),
    ("15", "Insurance (other than health)", 100),
    ("16b", "Interest (other)", 100),
    ("17", "Legal and professional services", 100),
    ("18", "Office expense", 100),
    ("20b", "Rent or lease (other business property)", 100),
    ("21", "Repairs and maintenance", 100),
    ("22", "Supplies", 100),
    ("23", "Taxes and licenses", 100),
    ("24a", "Travel", 100),
    ("24b", "Deductible meals", 50),
    ("25", "Utilities", 100),
    ("26", "Wages", 100),
    ("27a", "Other expenses", 100),
];

/// Words in a category name that point at a line, checked in order (first match wins).
const KEYWORDS: [(&str, &[&str]); 16] = [
    (
        "24b",
        &["meal", "meals", "dining", "restaurant", "restaurants"],
    ),
    ("8", &["advertising", "marketing", "ads"]),
    (
        "9",
        &[
            "car", "truck", "vehicle", "auto", "gas", "fuel", "mileage", "parking", "tolls",
        ],
    ),
    (
        "10",
        &["commission", "commissions", "merchant", "processing"],
    ),
    (
        "11",
        &[
            "contractor",
            "contractors",
            "contract",
            "freelancer",
            "freelancers",
        ],
    ),
    ("15", &["insurance"]),
    ("16b", &["interest"]),
    (
        "17",
        &[
            "legal",
            "professional",
            "accounting",
            "accountant",
            "bookkeeping",
            "lawyer",
        ],
    ),
    (
        "18",
        &[
            "office",
            "software",
            "postage",
            "shipping",
            "hosting",
            "subscriptions",
            "saas",
        ],
    ),
    ("20b", &["rent", "lease", "coworking"]),
    ("21", &["repair", "repairs", "maintenance"]),
    ("22", &["supplies", "materials", "equipment"]),
    ("23", &["taxes", "licenses", "license", "permits", "fees"]),
    (
        "24a",
        &["travel", "airfare", "flights", "hotel", "hotels", "lodging"],
    ),
    (
        "25",
        &[
            "utilities",
            "phone",
            "internet",
            "electric",
            "electricity",
            "mobile",
        ],
    ),
    ("26", &["wages", "payroll", "salaries"]),
];

/// The line a category goes to by its name alone.
pub fn default_line(category: &str) -> &'static str {
    let lower = category.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for (line, keys) in KEYWORDS {
        if words.iter().any(|w| keys.contains(w)) {
            return line;
        }
    }
    "27a"
}

/// A line the person can put a category on.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineChoice {
    pub line: String,
    pub label: String,
}

pub fn line_choices() -> Vec<LineChoice> {
    LINES
        .iter()
        .map(|(line, label, _)| LineChoice {
            line: line.to_string(),
            label: label.to_string(),
        })
        .collect()
}

fn line_info(code: &str) -> Option<(&'static str, &'static str, i64)> {
    LINES.iter().copied().find(|(c, _, _)| *c == code)
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleCLine {
    pub line: String,
    pub label: String,
    /// What was spent on the line.
    pub cents: i64,
    /// What can be deducted (half of meals; all of the rest).
    pub deductible_cents: i64,
    pub categories: Vec<CategoryRow>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleC {
    pub year: i32,
    /// Line 1: business income in the year.
    pub gross_receipts_cents: i64,
    pub income: Vec<CategoryRow>,
    pub lines: Vec<ScheduleCLine>,
    /// Line 28: total deductible expenses.
    pub expenses_cents: i64,
    /// Line 31: gross receipts less deductible expenses.
    pub net_profit_cents: i64,
}

/// The extra tax a year of business profit adds to the household's tax.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxOnProfit {
    pub profit_cents: i64,
    pub se_tax_cents: i64,
    pub federal_cents: i64,
    pub state_cents: i64,
    pub total_cents: i64,
    pub per_quarter_cents: i64,
    /// Federal (self-employment plus income tax) due by the next payment, less what is paid.
    pub next_federal_cents: i64,
    /// State income tax due by the next payment, less what is paid.
    pub next_state_cents: i64,
    /// What is left to pay for the year after the payments made.
    pub left_cents: i64,
    /// The household's whole federal tax for the year (income tax and self-employment tax).
    pub household_federal_cents: i64,
    /// What the year's estimated payments to the IRS need to add up to.
    pub required_federal_cents: i64,
    /// True when last year's tax (the safe harbor) asks for less than 90% of this year's.
    pub safe_harbor_used: bool,
    /// True when withholding leaves under $1,000 owed, so no estimated payment is needed.
    pub under_1000: bool,
}

/// Last year's federal return, for the safe harbor.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PriorYearTax {
    /// Total tax (Form 1040 line 24).
    pub total_tax_cents: i64,
    /// Adjusted gross income (Form 1040 line 11).
    pub agi_cents: i64,
}

/// What the IRS needs paid in a year to avoid an underpayment penalty, after withholding:
/// the smaller of 90% of this year's tax and 100% of last year's (110% when last year's AGI
/// was over $150,000, or $75,000 married filing separately). Nothing is needed when withholding
/// leaves under $1,000 owed. Source: IRS Form 1040-ES instructions and IRC section 6654(d), (e).
pub struct FederalPlan {
    pub fs: FilingStatus,
    /// Federal tax withheld from pay this year; None when it isn't known yet.
    pub withheld: Option<i64>,
    pub prior: Option<PriorYearTax>,
}

/// The safe-harbor share of last year's tax, in percent.
pub fn safe_harbor_rate(fs: FilingStatus, prior_agi: i64) -> i64 {
    let line = match fs {
        FilingStatus::MarriedSeparate => 7_500_000,
        _ => 15_000_000,
    };
    if prior_agi > line {
        110
    } else {
        100
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuarterlyEstimate {
    pub year: i32,
    /// Days of the year counted so far (the whole year for a past year).
    pub days_counted: i64,
    pub profit_so_far_cents: i64,
    /// From the Business transactions, stretched to a full year.
    pub from_transactions: TaxOnProfit,
    /// From the plan's self-employed income for the year; None when the plan has none.
    pub from_plan: Option<TaxOnProfit>,
    /// The household wages the business profit is stacked on.
    pub wages_cents: i64,
    /// Next IRS due date for a 1040-ES payment, and which payment it is (1 to 4).
    pub next_due: String,
    pub next_payment: u8,
    /// Estimated payments made for the year so far.
    pub paid_federal_cents: i64,
    pub paid_state_cents: i64,
    /// Federal tax withheld from pay for the year; None when a job has no paystub yet.
    pub withheld_federal_cents: Option<i64>,
    pub prior_year: Option<PriorYearTax>,
    /// 100 or 110 when last year's tax is known.
    pub safe_harbor_rate: Option<i64>,
    pub state_is_estimate: bool,
}

/// Fill in what is due next on `t`, given payment `k`, what is paid, and the federal plan.
/// Without known withholding the federal part is the tax the business adds, as before.
fn apply_payments(
    t: &mut TaxOnProfit,
    k: u8,
    paid_federal: i64,
    paid_state: i64,
    plan: &FederalPlan,
) {
    let business_federal = t.se_tax_cents + t.federal_cents;
    if let Some(withheld) = plan.withheld {
        let total = t.household_federal_cents;
        let ninety = (total * 9 + 9) / 10;
        let harbor = plan
            .prior
            .map(|p| p.total_tax_cents.max(0) * safe_harbor_rate(plan.fs, p.agi_cents) / 100);
        let target = harbor.map_or(ninety, |h| h.min(ninety));
        t.safe_harbor_used = harbor.is_some_and(|h| h < ninety);
        t.under_1000 = total - withheld < 100_000;
        t.required_federal_cents = if t.under_1000 {
            0
        } else {
            (target - withheld).max(0)
        };
    } else {
        t.required_federal_cents = business_federal;
    }
    let federal = t.required_federal_cents;
    t.next_federal_cents = due_by(federal, k, paid_federal);
    t.next_state_cents = due_by(t.state_cents, k, paid_state);
    t.left_cents = (federal - paid_federal).max(0) + (t.state_cents - paid_state).max(0);
}

/// Martin Luther King Jr. Day (third Monday of January) and DC Emancipation Day (April 16,
/// observed on the Friday or Monday next to a weekend), the holidays that can move a due date.
fn is_holiday(d: NaiveDate) -> bool {
    use chrono::Weekday;
    match d.month() {
        1 => d.weekday() == Weekday::Mon && (15..=21).contains(&d.day()),
        4 => {
            let e = NaiveDate::from_ymd_opt(d.year(), 4, 16).expect("valid date");
            let observed = match e.weekday() {
                Weekday::Sat => e - chrono::Duration::days(1),
                Weekday::Sun => e + chrono::Duration::days(1),
                _ => e,
            };
            d == observed
        }
        _ => false,
    }
}

/// A due date that falls on a weekend or holiday moves to the next business day.
fn next_business_day(mut d: NaiveDate) -> NaiveDate {
    use chrono::Weekday;
    while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) || is_holiday(d) {
        d += chrono::Duration::days(1);
    }
    d
}

/// The 1040-ES due dates for a tax year, moved off weekends and holidays.
pub fn due_dates(year: i32) -> [NaiveDate; 4] {
    let d = |y, m, day| next_business_day(NaiveDate::from_ymd_opt(y, m, day).expect("valid date"));
    [
        d(year, 4, 15),
        d(year, 6, 15),
        d(year, 9, 15),
        d(year + 1, 1, 15),
    ]
}

/// What is due by payment `k` (1 to 4) of a year's `total`, less what is `paid`: the IRS
/// expects a quarter of the year's tax by each due date, so an early overpayment carries on.
pub fn due_by(total: i64, k: u8, paid: i64) -> i64 {
    let k = i64::from(k.clamp(1, 4));
    ((total.max(0) * k + 3) / 4 - paid).max(0)
}

pub(crate) fn active_in(s: &StreamRow, year: i32) -> bool {
    s.annual_cents > 0
        && s.start_year.is_none_or(|y| y <= year)
        && s.end_year.is_none_or(|y| y >= year)
}

pub(crate) fn is_wages(s: &StreamRow) -> bool {
    let kind = s.kind.as_deref().unwrap_or("").trim().to_ascii_lowercase();
    matches!(kind.as_str(), "" | "wages") && !s.self_employed
}

/// Household taxable wages in `year` (gross less pre-tax saving).
fn plan_wages(h: &Household, year: i32) -> i64 {
    h.streams
        .iter()
        .filter(|s| active_in(s, year) && is_wages(s))
        .map(|s| (s.annual_cents - s.contribution_cents - s.hsa_cents).max(0))
        .sum()
}

/// Payroll (Social Security and Medicare) wages in `year`, for everyone or for one person.
/// A 401(k) deferral is still a payroll wage (IRC section 3121(a)(5)(C) and (v)(1)(A)); HSA
/// saving through a cafeteria plan is not (section 3121(a)(5)(G)).
fn plan_payroll_wages(h: &Household, year: i32, person: Option<usize>) -> i64 {
    h.streams
        .iter()
        .filter(|s| active_in(s, year) && is_wages(s))
        .filter(|s| person.is_none_or(|p| s.person == p))
        .map(|s| (s.annual_cents - s.hsa_cents).max(0))
        .sum()
}

/// Whose business it is: the person with self-employed income in the plan, or the only person.
/// None when the plan can't tell, and then the owner is taken to have no wages of their own,
/// which never understates the self-employment tax.
fn business_owner(h: &Household, year: i32) -> Option<usize> {
    h.streams
        .iter()
        .find(|s| active_in(s, year) && s.self_employed)
        .map(|s| s.person)
        .or_else(|| (h.people.len() == 1).then_some(0))
}

/// The wages a year of business profit is stacked on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wages {
    /// The household's wages for income tax (gross less 401(k) and HSA saving).
    pub taxable: Money,
    /// The owner's own payroll wages, which share the owner's Social Security wage base.
    pub owner_payroll: Money,
    /// Everyone's payroll wages, which count toward the additional Medicare tax threshold.
    pub household_payroll: Money,
}

impl Wages {
    /// Wages that are all the owner's, with no pre-tax saving.
    pub fn owners(m: Money) -> Wages {
        Wages {
            taxable: m,
            owner_payroll: m,
            household_payroll: m,
        }
    }

    fn of_plan(h: &Household, year: i32) -> Wages {
        let owner = business_owner(h, year);
        Wages {
            taxable: Money::from_cents(plan_wages(h, year)),
            owner_payroll: Money::from_cents(
                owner.map_or(0, |p| plan_payroll_wages(h, year, Some(p))),
            ),
            household_payroll: Money::from_cents(plan_payroll_wages(h, year, None)),
        }
    }
}

/// The plan's self-employed income in `year`, if it has any.
fn plan_business(h: &Household, year: i32) -> Option<i64> {
    let v: Vec<i64> = h
        .streams
        .iter()
        .filter(|s| active_in(s, year) && s.self_employed)
        .map(|s| s.annual_cents)
        .collect();
    (!v.is_empty()).then(|| v.iter().sum())
}

/// The tax `profit` adds on top of `wages` for a household filing `fs` in `state`. The
/// owner's own payroll wages share their Social Security wage base; everyone's count toward
/// the additional Medicare threshold (Schedule SE lines 8 to 10 and Form 8959).
pub fn tax_on_profit(
    fs: FilingStatus,
    state: &str,
    pay: Wages,
    profit: Money,
) -> Result<TaxOnProfit, String> {
    let wages = pay.taxable;
    let fed = FederalTaxYear::y2026();
    let states = StateTaxYear::y2026();
    let state_tax = |agi: Money| {
        states
            .income_tax(state, fs, agi)
            .ok_or_else(|| format!("unknown state {state}"))
    };
    let base = fed.income_tax(
        fs,
        FederalInput {
            ordinary_income: wages,
            ..Default::default()
        },
    );
    let base_state = state_tax(base.agi)?;
    let profit = profit.max(Money::ZERO);
    let se =
        fed.self_employment_tax_in_household(fs, profit, pay.owner_payroll, pay.household_payroll);
    let before_qbi = fed.income_tax(
        fs,
        FederalInput {
            ordinary_income: wages + profit,
            adjustments: se.deduction,
            ..Default::default()
        },
    );
    let qbi = qbi_deduction(fs, profit - se.deduction, before_qbi.taxable_income);
    let with = fed.income_tax(
        fs,
        FederalInput {
            ordinary_income: wages + profit,
            adjustments: se.deduction,
            qbi,
            ..Default::default()
        },
    );
    let federal = (with.income_tax - base.income_tax).max(Money::ZERO);
    let st = (state_tax(with.agi)? - base_state).max(Money::ZERO);
    let total = se.tax + federal + st;
    Ok(TaxOnProfit {
        profit_cents: profit.cents(),
        se_tax_cents: se.tax.cents(),
        federal_cents: federal.cents(),
        state_cents: st.cents(),
        total_cents: total.cents(),
        per_quarter_cents: (total.cents() + 3) / 4,
        next_federal_cents: 0,
        next_state_cents: 0,
        left_cents: total.cents(),
        household_federal_cents: (with.income_tax + se.tax).cents(),
        required_federal_cents: (se.tax + federal).cents(),
        safe_harbor_used: false,
        under_1000: false,
    })
}

impl App {
    /// Last year's federal total tax and AGI, if entered.
    pub fn prior_year_tax(&self) -> Option<PriorYearTax> {
        self.db
            .get_setting(PRIOR_YEAR_TAX_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str::<Option<PriorYearTax>>(&j).ok())
            .flatten()
    }

    /// Save last year's total tax and AGI; None forgets them.
    pub fn set_prior_year_tax(&self, prior: Option<PriorYearTax>) -> Result<(), String> {
        self.require_edit()?;
        if prior.is_some_and(|p| p.total_tax_cents < 0 || p.agi_cents < 0) {
            return Err("Enter last year's total tax and AGI as amounts of zero or more.".into());
        }
        let json = serde_json::to_string(&prior).map_err(|e| e.to_string())?;
        self.db
            .set_setting(PRIOR_YEAR_TAX_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// Category -> line choices the person made.
    pub fn schedule_c_map(&self) -> BTreeMap<String, String> {
        self.db
            .get_setting(SCHEDULE_C_MAP_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    /// Put `category` on Schedule C `line`; None goes back to the line its name suggests.
    pub fn set_schedule_c_line(&self, category: &str, line: Option<&str>) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        let mut map = self.schedule_c_map();
        match line.map(str::trim).filter(|l| !l.is_empty()) {
            Some(l) => {
                if line_info(l).is_none() {
                    return Err(format!("There is no Schedule C line {l}."));
                }
                map.insert(category.to_string(), l.to_string());
            }
            None => {
                map.remove(category);
            }
        }
        let json = serde_json::to_string(&map).map_err(|e| e.to_string())?;
        self.db
            .set_setting(SCHEDULE_C_MAP_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// Business income and spending in `year`, on Schedule C lines.
    pub fn schedule_c(&self, year: i32) -> Result<ScheduleC, String> {
        let start = NaiveDate::from_ymd_opt(year, 1, 1).ok_or("Choose a year.")?;
        let p = PeriodKey::containing(Grain::Year, start);
        let totals = |m| {
            self.db
                .side_category_totals(p, m, Some(Side::Business))
                .map_err(|e| e.to_string())
        };
        let income: Vec<CategoryRow> = totals(Metric::Income)?
            .into_iter()
            .filter(|(_, m)| !m.is_zero())
            .map(|(category, m)| CategoryRow {
                category,
                cents: m.cents(),
            })
            .collect();
        let map = self.schedule_c_map();
        let mut by_line: BTreeMap<&'static str, Vec<CategoryRow>> = BTreeMap::new();
        for (category, m) in totals(Metric::Spending)? {
            // Income tax paid (estimated payments) is not a business cost.
            if m.is_zero() || is_tax_payment_category(&category) {
                continue;
            }
            let line = map
                .get(&category)
                .and_then(|l| line_info(l))
                .map(|(c, _, _)| c)
                .unwrap_or_else(|| default_line(&category));
            by_line.entry(line).or_default().push(CategoryRow {
                category,
                cents: m.cents(),
            });
        }
        let lines: Vec<ScheduleCLine> = LINES
            .iter()
            .filter_map(|(code, label, pct)| {
                let cats = by_line.remove(code)?;
                let cents: i64 = cats.iter().map(|c| c.cents).sum();
                Some(ScheduleCLine {
                    line: code.to_string(),
                    label: label.to_string(),
                    cents,
                    deductible_cents: cents * pct / 100,
                    categories: cats,
                })
            })
            .collect();
        let gross: i64 = income.iter().map(|c| c.cents).sum();
        let expenses: i64 = lines.iter().map(|l| l.deductible_cents).sum();
        Ok(ScheduleC {
            year,
            gross_receipts_cents: gross,
            income,
            lines,
            expenses_cents: expenses,
            net_profit_cents: gross - expenses,
        })
    }

    /// The quarterly estimated tax for this year's business profit. Until the last payment for
    /// a year is due (January 15, or the next business day), it is still that year's estimate.
    pub fn quarterly_estimate(&self) -> Result<QuarterlyEstimate, String> {
        let today = (self.clock)();
        let year = year_for(today);
        let h = self.household()?;
        let fs: FilingStatus = serde_json::from_value(serde_json::Value::String(h.filing.clone()))
            .map_err(|_| "Choose a filing status.".to_string())?;
        let sc = self.schedule_c(year)?;
        let days_in_year = if NaiveDate::from_ymd_opt(year, 2, 29).is_some() {
            366
        } else {
            365
        };
        let days = if year < today.year() {
            days_in_year
        } else {
            i64::from(today.ordinal())
        };
        let so_far = sc.net_profit_cents;
        let annual = (so_far as i128 * days_in_year as i128 / days as i128) as i64;
        let pay = Wages::of_plan(&h, year);
        let wages = pay.taxable;
        let mut from_transactions = tax_on_profit(fs, &h.state, pay, Money::from_cents(annual))?;
        let mut from_plan = plan_business(&h, year)
            .map(|c| tax_on_profit(fs, &h.state, pay, Money::from_cents(c)))
            .transpose()?;
        let (next_payment, next_due) = due_dates(year)
            .into_iter()
            .enumerate()
            .find(|(_, d)| *d >= today)
            .map(|(i, d)| (i as u8 + 1, d))
            .unwrap_or((4, due_dates(year)[3]));
        let (paid_federal, paid_state) = self.paid_for_year(year);
        let withheld = if wages.is_zero() {
            Some(0)
        } else {
            self.withholding_check_for(year)
                .ok()
                .filter(|c| c.missing.is_empty())
                .map(|c| c.federal.withheld_cents)
        };
        let prior = self.prior_year_tax();
        let plan = FederalPlan {
            fs,
            withheld,
            prior,
        };
        apply_payments(
            &mut from_transactions,
            next_payment,
            paid_federal,
            paid_state,
            &plan,
        );
        if let Some(p) = from_plan.as_mut() {
            apply_payments(p, next_payment, paid_federal, paid_state, &plan);
        }
        Ok(QuarterlyEstimate {
            year,
            days_counted: days,
            profit_so_far_cents: so_far,
            from_transactions,
            from_plan,
            wages_cents: wages.cents(),
            next_due: next_due.to_string(),
            next_payment,
            paid_federal_cents: paid_federal,
            paid_state_cents: paid_state,
            withheld_federal_cents: withheld,
            prior_year: prior,
            safe_harbor_rate: prior.map(|p| safe_harbor_rate(fs, p.agi_cents)),
            state_is_estimate: StateTaxYear::y2026()
                .rules(&h.state)
                .map(|s| s.approximate)
                .unwrap_or(false),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_find_their_line_by_name() {
        assert_eq!(default_line("Advertising"), "8");
        assert_eq!(default_line("Business meals"), "24b");
        assert_eq!(default_line("Business travel"), "24a");
        assert_eq!(default_line("Software"), "18");
        assert_eq!(default_line("Contract labor"), "11");
        assert_eq!(default_line("Legal and professional"), "17");
        assert_eq!(default_line("Phone"), "25");
        assert_eq!(default_line("Merchant fees"), "10");
        assert_eq!(default_line("Car insurance"), "9");
        // "Card" is not "car".
        assert_eq!(default_line("Gift cards"), "27a");
        assert_eq!(default_line("Uncategorized"), "27a");
    }

    #[test]
    fn every_keyword_line_exists() {
        for (line, _) in KEYWORDS {
            assert!(line_info(line).is_some(), "{line}");
        }
    }

    #[test]
    fn due_dates_run_into_next_january() {
        let d = due_dates(2026);
        assert_eq!(d[0].to_string(), "2026-04-15");
        assert_eq!(d[3].to_string(), "2027-01-15");
    }

    #[test]
    fn due_dates_move_off_weekends_and_holidays() {
        let d = due_dates(2028);
        // April 15, 2028 is a Saturday and Emancipation Day is observed Monday the 17th.
        assert_eq!(d[0].to_string(), "2028-04-18");
        // January 15, 2029 is Martin Luther King Jr. Day.
        assert_eq!(d[3].to_string(), "2029-01-16");
        // September 15, 2029 is a Saturday.
        assert_eq!(due_dates(2029)[2].to_string(), "2029-09-17");
    }

    fn sample(total: i64) -> TaxOnProfit {
        let mut t = tax_on_profit(
            FilingStatus::MarriedJoint,
            "TX",
            Wages::owners(Money::from_dollars(100_000)),
            Money::from_dollars(50_000),
        )
        .unwrap();
        t.household_federal_cents = total;
        t
    }

    #[test]
    fn the_safe_harbor_asks_for_the_smaller_of_two_amounts() {
        let plan = |withheld, prior| FederalPlan {
            fs: FilingStatus::MarriedJoint,
            withheld: Some(withheld),
            prior,
        };
        // No last year: 90% of this year's $30,000, less $10,000 withheld.
        let mut t = sample(3_000_000);
        apply_payments(&mut t, 1, 0, 0, &plan(1_000_000, None));
        assert_eq!(t.required_federal_cents, 1_700_000);
        assert!(!t.safe_harbor_used);
        // Last year's $20,000 at 100% is less than $27,000.
        let low = PriorYearTax {
            total_tax_cents: 2_000_000,
            agi_cents: 14_000_000,
        };
        apply_payments(&mut t, 1, 0, 0, &plan(1_000_000, Some(low)));
        assert_eq!(t.required_federal_cents, 1_000_000);
        assert_eq!(t.next_federal_cents, 250_000);
        assert!(t.safe_harbor_used);
        // Over $150,000 AGI last year means 110%.
        let high = PriorYearTax {
            total_tax_cents: 2_000_000,
            agi_cents: 16_000_000,
        };
        apply_payments(&mut t, 1, 0, 0, &plan(1_000_000, Some(high)));
        assert_eq!(t.required_federal_cents, 1_200_000);
        // Withholding leaving under $1,000 owed needs no estimates.
        apply_payments(&mut t, 1, 0, 0, &plan(2_950_000, None));
        assert!(t.under_1000);
        assert_eq!(t.required_federal_cents, 0);
    }

    #[test]
    fn without_known_withholding_the_business_tax_is_used() {
        let mut t = sample(3_000_000);
        let plan = FederalPlan {
            fs: FilingStatus::Single,
            withheld: None,
            prior: None,
        };
        apply_payments(&mut t, 4, 0, 0, &plan);
        assert_eq!(t.required_federal_cents, t.se_tax_cents + t.federal_cents);
    }

    #[test]
    fn married_separate_hits_110_percent_sooner() {
        assert_eq!(
            safe_harbor_rate(FilingStatus::MarriedSeparate, 8_000_000),
            110
        );
        assert_eq!(safe_harbor_rate(FilingStatus::Single, 8_000_000), 100);
        assert_eq!(safe_harbor_rate(FilingStatus::Single, 15_000_000), 100);
    }

    #[test]
    fn what_is_due_counts_payments_already_made() {
        assert_eq!(due_by(800_000, 1, 0), 200_000);
        assert_eq!(due_by(800_000, 3, 200_000), 400_000);
        // Paid ahead: nothing more is due yet.
        assert_eq!(due_by(800_000, 2, 500_000), 0);
        assert_eq!(due_by(-5, 4, 0), 0);
    }

    #[test]
    fn profit_adds_se_tax_and_income_tax() {
        let t = tax_on_profit(
            FilingStatus::Single,
            "TX",
            Wages::owners(Money::ZERO),
            Money::from_dollars(50_000),
        )
        .unwrap();
        // 15.3% of 92.35% of $50,000.
        assert_eq!(t.se_tax_cents, 706_478);
        assert_eq!(t.state_cents, 0);
        assert!(t.federal_cents > 0);
        assert_eq!(t.total_cents, t.se_tax_cents + t.federal_cents);
        assert!(t.per_quarter_cents * 4 >= t.total_cents);
    }

    #[test]
    fn no_profit_no_tax() {
        let t = tax_on_profit(
            FilingStatus::MarriedJoint,
            "CA",
            Wages::owners(Money::from_dollars(90_000)),
            Money::from_dollars(-5_000),
        )
        .unwrap();
        assert_eq!(t.total_cents, 0);
    }

    #[test]
    fn wages_push_profit_into_a_higher_bracket() {
        let alone = tax_on_profit(
            FilingStatus::Single,
            "TX",
            Wages::owners(Money::ZERO),
            Money::from_dollars(40_000),
        )
        .unwrap();
        let on_top = tax_on_profit(
            FilingStatus::Single,
            "TX",
            Wages::owners(Money::from_dollars(120_000)),
            Money::from_dollars(40_000),
        )
        .unwrap();
        assert!(on_top.federal_cents > alone.federal_cents);
    }
}
