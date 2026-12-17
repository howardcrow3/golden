//! The household profile the plan runs on, plus the assumption options a person can pick from.
//! Stored as JSON in the settings table.
use crate::App;
use chrono::{Datelike, NaiveDate};
use fin_core::{Money, Person};
use fin_plan::params::Assumptions;
use fin_plan::projection::{
    Accounts, IncomeStream, PlanInput, SocialSecurity, SpendingRule, WithdrawalOrder,
};
use fin_plan::tax::FilingStatus;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "household";
/// Set once the worked example's money has been looked for in the saved household.
pub(crate) const SAMPLE_CLEARED_KEY: &str = "household.sample_money_cleared";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonRow {
    /// A stable random id, so accounts and transactions can name their owner even if the
    /// person is renamed or the list is reordered. Filled in when missing.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub birth_date: String,
    pub retire_age: i32,
    /// Estimated Social Security per year in today's dollars (at the assumed claim age).
    pub ss_annual_cents: i64,
    /// How this adult relates to the first person: "self", "spouse" or "partner". Missing
    /// means "self" for the first person and "spouse" for the second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}

/// One source of earned income. Leave the years empty for "from now until that person retires";
/// set both to the same year for a one-time amount (a bonus, a stock vest, a sale).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamRow {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub label: String,
    /// Index into `people`.
    pub person: usize,
    pub annual_cents: i64,
    /// Business income: pays self-employment tax and gets the QBI deduction.
    #[serde(default)]
    pub self_employed: bool,
    #[serde(default)]
    pub start_year: Option<i32>,
    #[serde(default)]
    pub end_year: Option<i32>,
    #[serde(default)]
    pub contribution_cents: i64,
    /// What kind of income this is: empty or "wages" for a job, "pension" for a pension or
    /// annuity (starts when the person retires, lasts for life, no payroll tax) or "other" for
    /// rent and similar taxable income (starts now, no payroll tax). "public_pension" is a
    /// pension from government work (federal, state or local), which some states exempt.
    /// "military_pension" is military retired pay (starts now unless a start year is given),
    /// which many states exempt on their own terms.
    #[serde(default)]
    pub kind: Option<String>,
    /// Employer match per year, added to the pre-tax account while working.
    #[serde(default)]
    pub employer_match_cents: i64,
    /// Pre-tax HSA saving per year.
    #[serde(default)]
    pub hsa_cents: i64,
    /// Yearly growth above inflation in hundredths of a percent (200 is 2% a year). Missing
    /// means it keeps pace with inflation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_bp: Option<i32>,
    /// Growth stops at this yearly amount (a ceiling when growing, a floor when shrinking).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_cents: Option<i64>,
    /// Steps up or down in chosen years.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ChangeRow>,
}

/// A change to an amount in one year: set it to a new figure, raise or cut it by a percentage,
/// and/or change how fast it grows from then on. Empty parts leave that part alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRow {
    pub year: i32,
    /// From this year the amount is this, per year, in today's dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_cents: Option<i64>,
    /// A one-off change in hundredths of a percent: 1000 is a 10% raise, -2500 a 25% cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_bp: Option<i32>,
    /// Yearly growth above inflation from the next year on, in hundredths of a percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_bp: Option<i32>,
    /// What the change is for ("Promotion", "Kids leave home").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl ChangeRow {
    fn check(&self, what: &str, today: NaiveDate) -> Result<(), String> {
        if self.year < today.year() - 80 || self.year > today.year() + 80 {
            return Err(format!(
                "{what}: pick a change year near now, like {}.",
                today.year() + 5
            ));
        }
        if self.set_cents.is_some_and(|c| c < 0) {
            return Err(format!("{what}: a new amount cannot be negative."));
        }
        if self
            .step_bp
            .is_some_and(|b| !(-10_000..=100_000).contains(&b))
        {
            return Err(format!(
                "{what}: a one-off change should be from -100% to +1000%."
            ));
        }
        if self
            .growth_bp
            .is_some_and(|b| !(-5_000..=5_000).contains(&b))
        {
            return Err(format!(
                "{what}: yearly growth should be from -50% to +50%."
            ));
        }
        if self.set_cents.is_none() && self.step_bp.is_none() && self.growth_bp.is_none() {
            return Err(format!("{what}: say what changes in {}.", self.year));
        }
        Ok(())
    }

    fn to_engine(&self) -> fin_plan::schedule::AmountChange {
        fin_plan::schedule::AmountChange {
            year: self.year,
            set_to: self.set_cents.map(Money::from_cents),
            step: self.step_bp.map(|b| b as f64 / 10_000.0),
            growth: self.growth_bp.map(|b| b as f64 / 10_000.0),
        }
    }
}

/// The engine schedule for an amount with an optional growth rate, limit and changes.
pub(crate) fn schedule_of(
    base_cents: i64,
    growth_bp: Option<i32>,
    limit_cents: Option<i64>,
    changes: &[ChangeRow],
) -> fin_plan::schedule::Schedule {
    fin_plan::schedule::Schedule {
        base: Money::from_cents(base_cents),
        growth: growth_bp.unwrap_or(0) as f64 / 10_000.0,
        changes: changes.iter().map(ChangeRow::to_engine).collect(),
        limit: limit_cents.map(Money::from_cents),
    }
}

fn check_growth(
    what: &str,
    growth_bp: Option<i32>,
    limit_cents: Option<i64>,
) -> Result<(), String> {
    if growth_bp.is_some_and(|b| !(-5_000..=5_000).contains(&b)) {
        return Err(format!(
            "{what}: yearly growth should be from -50% to +50%."
        ));
    }
    if limit_cents.is_some_and(|c| c < 0) {
        return Err(format!("{what}: the limit cannot be negative."));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Household {
    pub people: Vec<PersonRow>,
    pub streams: Vec<StreamRow>,
    pub filing: String,
    pub state: String,
    pub spending_cents: i64,
    /// Planned one-off costs (and untaxed inflows when negative).
    #[serde(default)]
    pub events: Vec<EventRow>,
    pub cash_cents: i64,
    pub taxable_cents: i64,
    pub traditional_cents: i64,
    pub roth_cents: i64,
    /// Chosen option label per assumption key; missing means "the likeliest".
    #[serde(default)]
    pub picks: BTreeMap<String, String>,
    /// How spending responds to the portfolio in retirement: fixed, percent, vpw or guardrails.
    #[serde(default = "default_spending_rule")]
    pub spending_rule: String,
    /// Which accounts to draw first: standard, traditional_first, roth_first or blended.
    #[serde(default = "default_withdrawal_order")]
    pub withdrawal_order: String,
    /// Charge Medicare premiums (with IRMAA) from age 65.
    #[serde(default = "default_true")]
    pub medicare: bool,
    /// Add estimated healthcare costs: premiums before 65, out-of-pocket costs after, and an
    /// expected long-term care spell.
    #[serde(default)]
    pub health: bool,
    /// Yearly giving to charity (part of spending). From 70 and a half it can go straight from
    /// the IRA, which lowers taxable income.
    #[serde(default)]
    pub giving_cents: i64,
    /// The home the household owns, if it is part of the plan.
    #[serde(default)]
    pub home: Option<HomeRow>,
    /// Children: childcare, college and the child tax credit.
    #[serde(default)]
    pub children: Vec<ChildRow>,
    /// City or county income tax key (see `fin_plan::local`), if one applies.
    #[serde(default)]
    pub locality: Option<String>,
    /// Your own healthcare figures instead of the built-in estimates (used when `health` is on).
    #[serde(default)]
    pub health_detail: Option<HealthRow>,
    /// The first person's share of the pre-tax balance, in basis points (10000 is all of it);
    /// the second person owns the rest. Missing means split by each person's share of pay.
    #[serde(default)]
    pub traditional_first_bp: Option<i32>,
    /// Yearly spending on needs (housing, food, insurance, bills). Guardrails and the 4% rule
    /// never cut spending below it, so only wants are trimmed. Missing means no floor for
    /// guardrails and a quarter of spending for the 4% rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_cents: Option<i64>,
    /// A planned move to another state: its income tax applies from that year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_to: Option<MoveRow>,
    /// Accounts left alone until the first person reaches an age (required distributions
    /// still come out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<HoldRow>,
    /// Who inherits and what goes to charity, for the estate report. Missing means the
    /// children share equally and nothing is left to charity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estate: Option<crate::estate::EstateRow>,
    /// Purchases that come back every few years: a car, a roof, appliances.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replacements: Vec<ReplacementRow>,
    /// What happens if one partner dies: the settings, and whether this plan includes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub survivor: Option<SurvivorRow>,
    /// Yearly growth of everyday spending above inflation, in hundredths of a percent.
    /// Missing means spending keeps pace with inflation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spending_growth_bp: Option<i32>,
    /// Spending stops growing (or falling) at this yearly amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spending_limit_cents: Option<i64>,
    /// Everyday spending stepping up or down in chosen years (kids leave home, travel slows).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spending_changes: Vec<ChangeRow>,
    /// Student loans and how they are repaid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub student_loans: Vec<crate::student_loans::StudentLoanRow>,
    /// Stocks falling with age. None (or off) keeps the plan's fixed 60/40 assumption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glide: Option<GlideRow>,
    /// A what-if change in federal income tax law from a future year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_law: Option<TaxLawRow>,
}

/// A glide path: stock share in basis points (9000 is 90%) by the first person's age.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlideRow {
    /// Use it in the plan (otherwise it is only shown for comparison).
    pub on: bool,
    pub start_stock_bp: i32,
    pub end_stock_bp: i32,
    pub start_age: i32,
    pub end_age: i32,
}

impl GlideRow {
    pub fn path(&self) -> fin_plan::glide::GlidePath {
        fin_plan::glide::GlidePath {
            start_stock: self.start_stock_bp as f64 / 10_000.0,
            end_stock: self.end_stock_bp as f64 / 10_000.0,
            start_age: self.start_age,
            end_age: self.end_age,
        }
    }
}

/// A what-if federal tax change. `preset` is "higher", "pre2018", "lower" or "custom".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxLawRow {
    /// Use it in the plan (otherwise it is only compared).
    pub on: bool,
    pub preset: String,
    pub from_year: i32,
    /// Every rate moves by this share of itself, in basis points (1000 is 10% higher).
    #[serde(default)]
    pub rate_change_bp: i32,
    #[serde(default)]
    pub pre_2018_rates: bool,
    /// The standard deduction moves by this share, in basis points (-1500 is 15% smaller).
    #[serde(default)]
    pub deduction_change_bp: i32,
}

impl TaxLawRow {
    pub fn law(&self) -> fin_plan::taxlaw::TaxLaw {
        fin_plan::taxlaw::TaxLaw {
            from_year: self.from_year,
            rate_change: self.rate_change_bp as f64 / 10_000.0,
            pre_2018_rates: self.pre_2018_rates,
            deduction_change: self.deduction_change_bp as f64 / 10_000.0,
        }
    }

    /// A row for a ready-made change.
    pub fn from_preset(key: &str, on: bool) -> Option<TaxLawRow> {
        let l = fin_plan::taxlaw::preset(key)?;
        Some(TaxLawRow {
            on,
            preset: key.into(),
            from_year: l.from_year,
            rate_change_bp: (l.rate_change * 10_000.0).round() as i32,
            pre_2018_rates: l.pre_2018_rates,
            deduction_change_bp: (l.deduction_change * 10_000.0).round() as i32,
        })
    }
}

/// A partner's death at a chosen age. Every field but `person` may be left out, which means
/// the default assumption (see `fin_plan::survivor`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurvivorRow {
    /// Count the death in this plan. Off, the settings are kept for the Surviving partner view
    /// only. Make an alternate plan with it on to compare.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Index into `people` of the partner who dies.
    #[serde(default)]
    pub person: usize,
    /// Their age at death; missing means 85.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_age: Option<i32>,
    /// Share of the couple's spending the survivor keeps, basis points; missing means 70%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spending_bp: Option<i32>,
    /// Share of the partner's pensions the survivor keeps, basis points; missing means 50%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pension_bp: Option<i32>,
    /// Funeral and estate costs; missing means $15,000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_cents: Option<i64>,
    /// Life insurance paid to the survivor (tax free).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub insurance_cents: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

impl SurvivorRow {
    pub fn death_age_or_default(&self) -> i32 {
        self.death_age
            .unwrap_or(fin_plan::survivor::DEFAULT_DEATH_AGE)
    }

    fn check(&self, people: usize) -> Result<(), String> {
        if self.person >= people.max(2) {
            return Err("Choose which partner dies.".into());
        }
        if !(18..=120).contains(&self.death_age_or_default()) {
            return Err("Enter an age at death between 18 and 120.".into());
        }
        for bp in [self.spending_bp, self.pension_bp].into_iter().flatten() {
            if !(0..=15_000).contains(&bp) {
                return Err("Shares should be between 0% and 150%.".into());
            }
        }
        if self.final_cents.unwrap_or(0) < 0 || self.insurance_cents < 0 {
            return Err("Final expenses and life insurance cannot be negative.".into());
        }
        Ok(())
    }

    /// The engine's settings for the household's `people` (children set the filing status).
    pub fn to_engine(
        &self,
        people: &[Person],
        children: &[ChildRow],
    ) -> Option<fin_plan::survivor::Survivor> {
        let who = people.get(self.person)?;
        let death_year = who.birth_date.year() + self.death_age_or_default();
        // The last year a child (not a grandchild or other dependent) is under 19.
        let dependent_until = children
            .iter()
            .filter(|c| c.relation() == "child")
            .map(|c| c.year_born() + 18)
            .max();
        Some(fin_plan::survivor::Survivor {
            deceased: self.person,
            death_year,
            spending_share: self
                .spending_bp
                .map_or(fin_plan::survivor::DEFAULT_SPENDING_SHARE, |b| {
                    b as f64 / 10_000.0
                }),
            pension_share: self
                .pension_bp
                .map_or(fin_plan::survivor::DEFAULT_PENSION_SHARE, |b| {
                    b as f64 / 10_000.0
                }),
            final_costs: self
                .final_cents
                .map_or(fin_plan::survivor::DEFAULT_FINAL_COSTS, Money::from_cents),
            insurance: Money::from_cents(self.insurance_cents),
            dependent_until,
        })
    }
}

/// A purchase that repeats every few years, in today's dollars.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplacementRow {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub label: String,
    /// One purchase, after any trade-in or sale of the old one.
    pub cents: i64,
    pub every_years: i32,
    /// Year of the next purchase; missing means one cycle from now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_year: Option<i32>,
    /// The first person's age after which it is no longer bought; missing means for life.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_age: Option<i32>,
    /// Price growth above inflation in basis points a year (100 is 1%); missing means it keeps
    /// pace with inflation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_bp: Option<i32>,
    /// Switched off: kept in the list but left out of the plan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl ReplacementRow {
    fn check(&self, this_year: i32) -> Result<(), String> {
        let name = if self.label.trim().is_empty() {
            "A recurring purchase"
        } else {
            self.label.trim()
        };
        if self.cents < 0 {
            return Err(format!("{name}: the cost cannot be negative."));
        }
        if !(1..=fin_plan::recurring::MAX_EVERY).contains(&self.every_years) {
            return Err(format!(
                "{name}: choose how often, from every year to every {} years.",
                fin_plan::recurring::MAX_EVERY
            ));
        }
        if let Some(y) = self.first_year {
            if y < this_year - 60 || y > this_year + 80 {
                return Err(format!(
                    "{name}: enter the year of the next purchase, like {}.",
                    this_year + 2
                ));
            }
        }
        if let Some(a) = self.end_age {
            if !(18..=120).contains(&a) {
                return Err(format!(
                    "{name}: the last age should be between 18 and 120."
                ));
            }
        }
        if let Some(g) = self.growth_bp {
            if !(-1000..=1000).contains(&g) {
                return Err(format!(
                    "{name}: price growth above inflation should be between -10% and 10%."
                ));
            }
        }
        Ok(())
    }

    /// The engine's item; `first_birth_year` (the first person's) turns the end age into a year.
    pub fn to_engine(
        &self,
        this_year: i32,
        first_birth_year: i32,
    ) -> fin_plan::recurring::Replacement {
        fin_plan::recurring::Replacement {
            label: self.label.trim().to_string(),
            cost: Money::from_cents(self.cents),
            every_years: self.every_years,
            first_year: self.first_year.unwrap_or(this_year + self.every_years),
            last_year: self.end_age.map(|a| first_birth_year + a),
            real_growth: self.growth_bp.unwrap_or(0) as f64 / 10_000.0,
        }
    }
}

/// The first person's age before which each kind of account is not drawn on for spending.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxable: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traditional: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roth: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveRow {
    pub year: i32,
    pub state: String,
}

/// Healthcare estimates you can change. Money in cents; percentages in basis points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthRow {
    pub pre_65_cents: i64,
    pub post_65_cents: i64,
    /// Growth above inflation: 150 is 1.5%.
    pub excess_inflation_bp: i32,
    /// Age care starts; zero for no long-term care.
    pub ltc_start_age: i32,
    pub ltc_years: i32,
    pub ltc_annual_cents: i64,
    /// Chance care is needed: 5000 is 50%.
    pub ltc_chance_bp: i32,
}

/// A child or other dependent, with what you expect to pay on top of everyday spending.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChildRow {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub birth_year: i32,
    /// Full birth date (YYYY-MM-DD) when known; its year wins over `birth_year`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<String>,
    /// "child", "grandchild" or "dependent" (a parent or other relative you support).
    /// Missing means "child".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
    /// Age college starts; missing means 18.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub college_age: Option<i32>,
    /// Years of college you pay for; missing means 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub college_years: Option<i32>,
    /// Yearly childcare cost from birth through age 12.
    #[serde(default)]
    pub childcare_cents: i64,
    /// Yearly college cost you will pay for four years from age 18.
    #[serde(default)]
    pub college_cents: i64,
}

/// The home: its value, what is owed, and an optional sale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeRow {
    pub value_cents: i64,
    pub basis_cents: i64,
    pub mortgage_balance_cents: i64,
    /// Hundredths of a percent: 450 is 4.5%.
    pub mortgage_rate_bp: i32,
    pub mortgage_years_left: i32,
    #[serde(default)]
    pub sell_year: Option<i32>,
    /// Hundredths of a percent of the price: 600 is 6%.
    #[serde(default = "default_selling_cost")]
    pub selling_cost_bp: i32,
    #[serde(default)]
    pub replacement_cost_cents: i64,
    #[serde(default)]
    pub rent_after_cents: i64,
}

impl ChildRow {
    /// The birth year, from the full date when one is given.
    pub fn year_born(&self) -> i32 {
        self.birth_date
            .as_deref()
            .and_then(|d| NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok())
            .map_or(self.birth_year, |d| d.year())
    }
    pub fn college_start_age(&self) -> i32 {
        self.college_age
            .unwrap_or(fin_plan::family::COLLEGE_FIRST_AGE)
    }
    pub fn college_year_count(&self) -> i32 {
        self.college_years
            .unwrap_or(fin_plan::family::COLLEGE_YEARS)
    }
    /// "child", "grandchild" or "dependent".
    pub fn relation(&self) -> &str {
        self.relationship.as_deref().unwrap_or("child")
    }

    fn check(&self) -> Result<(), String> {
        let name = if self.name.trim().is_empty() {
            "A child"
        } else {
            self.name.trim()
        };
        if self.childcare_cents < 0 || self.college_cents < 0 {
            return Err("Childcare and college costs cannot be negative.".into());
        }
        if let Some(d) = self.birth_date.as_deref().filter(|d| !d.trim().is_empty()) {
            NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d")
                .map_err(|_| format!("{name}: enter the birth date as YYYY-MM-DD."))?;
        }
        if !(1900..=2200).contains(&self.year_born()) {
            return Err(format!("{name}: enter a four-digit birth year."));
        }
        if !matches!(self.relation(), "child" | "grandchild" | "dependent") {
            return Err(format!("{name}: choose child, grandchild or dependent."));
        }
        if !(14..=40).contains(&self.college_start_age()) {
            return Err(format!(
                "{name}: college should start between ages 14 and 40."
            ));
        }
        if !(1..=8).contains(&self.college_year_count()) {
            return Err(format!("{name}: college should last 1 to 8 years."));
        }
        Ok(())
    }
}

impl PersonRow {
    /// "self", "spouse" or "partner"; `index` is the person's place in the household.
    pub fn relation(&self, index: usize) -> &str {
        match self.relationship.as_deref() {
            Some(r) if !r.trim().is_empty() => r,
            _ if index == 0 => "self",
            _ => "spouse",
        }
    }
}

fn default_selling_cost() -> i32 {
    600
}

fn default_true() -> bool {
    true
}

fn default_spending_rule() -> String {
    "fixed".into()
}
fn default_withdrawal_order() -> String {
    "standard".into()
}

impl Household {
    fn spending_rule_value(&self) -> Result<SpendingRule, String> {
        Ok(match self.spending_rule.as_str() {
            "fixed" => SpendingRule::Fixed,
            // 4% of the portfolio each year, never below a quarter of planned spending.
            "percent" => SpendingRule::PercentOfPortfolio {
                rate: 0.04,
                floor: Money::from_cents(self.needs_cents.unwrap_or(self.spending_cents / 4)),
            },
            "vpw" => SpendingRule::Vpw { rate: 0.03 },
            "guardrails" => SpendingRule::Guardrails {
                band: 0.2,
                step: 0.1,
                floor: Money::from_cents(self.needs_cents.unwrap_or(0).max(0)),
            },
            _ => return Err("Choose a spending rule from the list.".into()),
        })
    }

    fn withdrawal_order_value(&self) -> Result<WithdrawalOrder, String> {
        Ok(match self.withdrawal_order.as_str() {
            "standard" => WithdrawalOrder::Standard,
            "traditional_first" => WithdrawalOrder::TraditionalFirst,
            "roth_first" => WithdrawalOrder::RothFirst,
            "blended" => WithdrawalOrder::Blended,
            _ => return Err("Choose a withdrawal order from the list.".into()),
        })
    }
}

/// The first version of the saved profile (one person, one salary); still read so earlier
/// installs keep their data.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyHousehold {
    birth_date: String,
    retire_age: i32,
    filing: String,
    state: String,
    salary_cents: i64,
    contribution_cents: i64,
    spending_cents: i64,
    cash_cents: i64,
    taxable_cents: i64,
    traditional_cents: i64,
    roth_cents: i64,
    ss_annual_cents: i64,
    #[serde(default)]
    picks: BTreeMap<String, String>,
}

impl From<LegacyHousehold> for Household {
    fn from(l: LegacyHousehold) -> Household {
        Household {
            people: vec![PersonRow {
                id: String::new(),
                name: "You".into(),
                birth_date: l.birth_date,
                retire_age: l.retire_age,
                ss_annual_cents: l.ss_annual_cents,
                relationship: None,
            }],
            streams: if l.salary_cents > 0 {
                vec![StreamRow {
                    id: String::new(),
                    label: "Salary".into(),
                    person: 0,
                    annual_cents: l.salary_cents,
                    self_employed: false,
                    kind: None,
                    employer_match_cents: 0,
                    hsa_cents: 0,
                    growth_bp: None,
                    limit_cents: None,
                    changes: vec![],
                    start_year: None,
                    end_year: None,
                    contribution_cents: l.contribution_cents,
                }]
            } else {
                vec![]
            },
            filing: l.filing,
            state: l.state,
            spending_cents: l.spending_cents,
            events: vec![],
            cash_cents: l.cash_cents,
            taxable_cents: l.taxable_cents,
            traditional_cents: l.traditional_cents,
            roth_cents: l.roth_cents,
            picks: l.picks,
            spending_rule: default_spending_rule(),
            withdrawal_order: default_withdrawal_order(),
            medicare: true,
            health: false,
            giving_cents: 0,
            home: None,
            children: vec![],
            locality: None,
            health_detail: None,
            traditional_first_bp: None,
            needs_cents: None,
            move_to: None,
            hold: None,
            estate: None,
            replacements: vec![],
            survivor: None,
            spending_growth_bp: None,
            spending_limit_cents: None,
            spending_changes: vec![],
            student_loans: vec![],
            glide: None,
            tax_law: None,
        }
    }
}

fn age_in(p: &Person, today: NaiveDate) -> i32 {
    p.age_on(today)
}

fn age_of(birth: &str, today: NaiveDate) -> Result<(NaiveDate, i32), String> {
    let b = NaiveDate::parse_from_str(birth, "%Y-%m-%d")
        .map_err(|_| "Enter birth dates as YYYY-MM-DD.".to_string())?;
    Ok((b, fin_core::person::age_on(b, today)))
}

impl Household {
    /// What Golden plans with before the person saves their own household: one person and no
    /// money at all (no income, savings, spending or Social Security), so no screen can show
    /// invented wealth as theirs. The birth date is a placeholder the screens mark as an example
    /// until it is replaced; `App::plan_needs_setup` tells screens to ask for the real plan.
    pub fn starter() -> Household {
        let mut h = Household::sample();
        h.streams.clear();
        h.spending_cents = 0;
        h.cash_cents = 0;
        h.taxable_cents = 0;
        h.traditional_cents = 0;
        h.roth_cents = 0;
        for p in &mut h.people {
            p.ss_annual_cents = 0;
        }
        h
    }

    /// Whether any money has been entered: income, savings, spending, Social Security, a home,
    /// student loans or one-off events. A household without any has nothing real to project.
    pub fn has_money(&self) -> bool {
        self.streams.iter().any(|s| s.annual_cents != 0)
            || self.spending_cents != 0
            || self.cash_cents != 0
            || self.taxable_cents != 0
            || self.traditional_cents != 0
            || self.roth_cents != 0
            || self.giving_cents != 0
            || self.people.iter().any(|p| p.ss_annual_cents != 0)
            || self.home.is_some()
            || !self.events.is_empty()
            || !self.student_loans.is_empty()
    }

    /// Clear money that is still exactly the worked example's (`sample`). Before 0.8.1 the app
    /// showed the sample to a new user and saved all of it the first time any field was saved
    /// (Settings > Family, for example), so its $1.05M of savings and $180K salary then looked
    /// like the person's own. Only done when most of the sample's distinctive amounts are all
    /// still there, so a real household that happens to share one round number is left alone.
    /// Returns whether anything changed.
    pub fn clear_sample_money(&mut self) -> bool {
        let s = Household::sample();
        let salary = |h: &Household| {
            h.streams.len() == 1
                && h.streams[0].label == "Salary"
                && h.streams[0].annual_cents == s.streams[0].annual_cents
                && h.streams[0].contribution_cents == s.streams[0].contribution_cents
        };
        let ss = |h: &Household| {
            h.people
                .first()
                .is_some_and(|p| p.ss_annual_cents == s.people[0].ss_annual_cents)
        };
        let checks = [
            salary(self),
            self.spending_cents == s.spending_cents,
            self.cash_cents == s.cash_cents,
            self.taxable_cents == s.taxable_cents,
            self.traditional_cents == s.traditional_cents,
            self.roth_cents == s.roth_cents,
            ss(self),
        ];
        if checks.iter().filter(|c| **c).count() < 5 {
            return false;
        }
        if checks[0] {
            self.streams.clear();
        }
        if checks[1] {
            self.spending_cents = 0;
        }
        if checks[2] {
            self.cash_cents = 0;
        }
        if checks[3] {
            self.taxable_cents = 0;
        }
        if checks[4] {
            self.traditional_cents = 0;
        }
        if checks[5] {
            self.roth_cents = 0;
        }
        if checks[6] {
            self.people[0].ss_annual_cents = 0;
        }
        true
    }

    /// A worked example household (two decades of savings, a $180K salary) for tests and
    /// previews. Never shown or saved as the person's own: new users start from `starter`.
    pub fn sample() -> Household {
        let mut h: Household = LegacyHousehold {
            birth_date: "1981-06-15".into(),
            retire_age: 62,
            filing: "married_joint".into(),
            state: "TX".into(),
            salary_cents: 18_000_000,
            contribution_cents: 2_350_000,
            spending_cents: 9_000_000,
            cash_cents: 3_000_000,
            taxable_cents: 15_000_000,
            traditional_cents: 60_000_000,
            roth_cents: 12_000_000,
            ss_annual_cents: 3_800_000,
            picks: BTreeMap::new(),
        }
        .into();
        // No id until saved: a sample id would be the same on every computer.
        h.people[0].id = String::new();
        h
    }

    pub fn from_json(json: &str) -> Result<Household, String> {
        match serde_json::from_str::<Household>(json) {
            Ok(h) => Ok(h),
            Err(_) => serde_json::from_str::<LegacyHousehold>(json)
                .map(Household::from)
                .map_err(|e| e.to_string()),
        }
    }

    /// First person's age (the plan runs to their horizon age).
    pub fn age_on(&self, today: NaiveDate) -> Result<i32, String> {
        let p = self.people.first().ok_or("Add at least one person.")?;
        Ok(age_of(&p.birth_date, today)?.1)
    }

    pub fn validate(&self, today: NaiveDate) -> Result<(), String> {
        if self.people.is_empty() || self.people.len() > 4 {
            return Err("A household needs between one and four people.".into());
        }
        for p in &self.people {
            let name = if p.name.trim().is_empty() {
                "A person"
            } else {
                p.name.trim()
            };
            let (_, age) = age_of(&p.birth_date, today)?;
            if !(18..=100).contains(&age) {
                return Err(format!(
                    "{name}: birth date should make them between 18 and 100."
                ));
            }
            if p.retire_age < age {
                return Err(format!(
                    "{name}: retirement age must be at or after their current age."
                ));
            }
            if p.retire_age > 100 {
                return Err(format!("{name}: retirement age is too high."));
            }
            if p.ss_annual_cents < 0 {
                return Err("Amounts cannot be negative.".into());
            }
            if let Some(r) = p.relationship.as_deref().filter(|r| !r.trim().is_empty()) {
                if !matches!(r, "self" | "spouse" | "partner") {
                    return Err(format!("{name}: choose self, spouse or partner."));
                }
            }
        }
        if let Some(bp) = self.traditional_first_bp {
            if !(0..=10_000).contains(&bp) {
                return Err("The pre-tax account share should be from 0% to 100%.".into());
            }
        }
        if self.streams.len() > 20 {
            return Err("That is more income sources than Golden can plan with (20).".into());
        }
        for s in &self.streams {
            if s.person >= self.people.len() {
                return Err(format!("{}: choose which person earns it.", s.label));
            }
            if s.annual_cents < 0 || s.contribution_cents < 0 {
                return Err("Amounts cannot be negative.".into());
            }
            if let (Some(a), Some(b)) = (s.start_year, s.end_year) {
                if b < a {
                    return Err(format!(
                        "{}: the last year is before the first year.",
                        s.label
                    ));
                }
            }
            check_growth(&s.label, s.growth_bp, s.limit_cents)?;
            if s.changes.len() > 30 {
                return Err(format!(
                    "{}: that is too many changes (30 at most).",
                    s.label
                ));
            }
            for c in &s.changes {
                c.check(&s.label, today)?;
            }
            for y in [s.start_year, s.end_year].into_iter().flatten() {
                if y < today.year() - 1 || y > today.year() + 80 {
                    return Err(format!(
                        "{}: pick years between now and {}.",
                        s.label,
                        today.year() + 80
                    ));
                }
            }
        }
        check_growth(
            "Spending",
            self.spending_growth_bp,
            self.spending_limit_cents,
        )?;
        if self.spending_changes.len() > 30 {
            return Err("Spending: that is too many changes (30 at most).".into());
        }
        for c in &self.spending_changes {
            c.check("Spending", today)?;
        }
        if self.student_loans.len() > 20 {
            return Err("That is more student loans than Golden can plan with (20).".into());
        }
        for l in &self.student_loans {
            l.check(self.people.len(), today)?;
        }
        if self.state.len() != 2 || !self.state.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err("State should be a two-letter code like TX.".into());
        }
        if let Some(m) = &self.move_to {
            if m.state.len() != 2 || !m.state.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err("The state you move to should be a two-letter code like FL.".into());
            }
            if !(1900..=2200).contains(&m.year) {
                return Err("Enter the year of the move, like 2030.".into());
            }
        }
        if self.replacements.len() > 40 {
            return Err("That is more recurring purchases than Golden can plan with (40).".into());
        }
        for r in &self.replacements {
            r.check(today.year())?;
        }
        if let Some(sv) = &self.survivor {
            sv.check(self.people.len())?;
        }
        if let Some(h) = &self.hold {
            if [h.taxable, h.traditional, h.roth]
                .into_iter()
                .flatten()
                .any(|a| !(1..=120).contains(&a))
            {
                return Err("Enter the age to start using an account, like 60.".into());
            }
        }
        if [
            self.spending_cents,
            self.cash_cents,
            self.taxable_cents,
            self.traditional_cents,
            self.roth_cents,
        ]
        .iter()
        .any(|c| *c < 0)
        {
            return Err("Amounts cannot be negative.".into());
        }
        let defaults = Assumptions::defaults();
        for (k, label) in &self.picks {
            let p = defaults.get(k).map_err(|e| e.to_string())?;
            if !p.options.iter().any(|o| &o.label == label) {
                return Err(format!("'{k}' has no option '{label}'."));
            }
        }
        Ok(())
    }

    /// Every recurring purchase the plan makes (switched-off items left out), in year order,
    /// from this year until the first person turns 95.
    pub fn replacement_schedule(
        &self,
        today: NaiveDate,
    ) -> Result<Vec<fin_plan::recurring::Occurrence>, String> {
        let p = self.people.first().ok_or("Add at least one person.")?;
        let (birth, age) = age_of(&p.birth_date, today)?;
        let year = today.year();
        let items: Vec<_> = self
            .replacements
            .iter()
            .filter(|r| !r.off)
            .map(|r| r.to_engine(year, birth.year()))
            .collect();
        Ok(fin_plan::recurring::schedule(&items, year, year + 95 - age))
    }

    /// Build the engine's plan: every person, every income stream, Social Security per person.
    pub fn plan_input(&self, today: NaiveDate) -> Result<PlanInput, String> {
        self.validate(today)?;
        let year = today.year();
        let filing: FilingStatus =
            serde_json::from_value(serde_json::Value::String(self.filing.clone()))
                .map_err(|_| "Choose a filing status.".to_string())?;
        let mut people = vec![];
        let mut retire_year = vec![];
        let mut ss = vec![];
        for (i, p) in self.people.iter().enumerate() {
            let (birth, age) = age_of(&p.birth_date, today)?;
            people.push(Person {
                id: format!("p{i}"),
                name: p.name.trim().to_string(),
                birth_date: birth,
                is_dependent: false,
            });
            // Last year of work: the year before they reach retirement age.
            retire_year.push(year + (p.retire_age - age) - 1);
            if p.ss_annual_cents > 0 {
                ss.push(SocialSecurity {
                    person: i,
                    annual_benefit: Money::from_cents(p.ss_annual_cents),
                    claim_age: 67,
                });
            }
        }
        let mut streams = vec![];
        for s in &self.streams {
            let kind = s.kind.as_deref().unwrap_or("").trim().to_ascii_lowercase();
            let exempt = match kind.as_str() {
                "" | "wages" => false,
                "pension" | "public_pension" | "military_pension" | "other" => true,
                other => return Err(format!("Unknown income type \"{other}\".")),
            };
            if s.employer_match_cents < 0 || s.hsa_cents < 0 || s.contribution_cents < 0 {
                return Err("Savings and match amounts cannot be negative.".into());
            }
            let (default_start, default_end) = match kind.as_str() {
                "pension" | "public_pension" => (retire_year[s.person], year + 100),
                // Military retirees often draw retired pay while still working elsewhere.
                "military_pension" | "other" => (year, year + 100),
                _ => (year, retire_year[s.person]),
            };
            let start = s.start_year.unwrap_or(default_start);
            let end = s.end_year.unwrap_or(default_end);
            if end < start || s.annual_cents == 0 {
                continue; // already retired, or nothing earned
            }
            // An amount that changes over time becomes one engine stream per run of years
            // with the same amount.
            let sched = schedule_of(s.annual_cents, s.growth_bp, s.limit_cents, &s.changes);
            let pieces = if sched.is_flat() {
                vec![(start, end, Money::from_cents(s.annual_cents))]
            } else {
                // Year 1 is the first year it is paid; one already being paid counts from now.
                let first = start.max(year);
                let mut pieces = fin_plan::schedule::runs(&sched.amounts(start, end));
                pieces.retain(|(_, e, _)| *e >= first);
                for p in &mut pieces {
                    p.0 = p.0.max(first);
                }
                pieces
            };
            for (start, end, gross) in pieces {
                if gross == Money::ZERO {
                    continue;
                }
                streams.push(IncomeStream {
                    label: s.label.clone(),
                    person: s.person,
                    annual_gross: gross,
                    start_year: start,
                    end_year: end,
                    traditional_contribution: if exempt {
                        Money::ZERO
                    } else {
                        Money::from_cents(s.contribution_cents.min(gross.cents()))
                    },
                    self_employed: s.self_employed && !exempt,
                    payroll_exempt: exempt,
                    pension: matches!(
                        kind.as_str(),
                        "pension" | "public_pension" | "military_pension"
                    ),
                    public_pension: kind == "public_pension",
                    military_pension: kind == "military_pension",
                    employer_match: if exempt {
                        Money::ZERO
                    } else {
                        Money::from_cents(s.employer_match_cents)
                    },
                    hsa: if exempt {
                        Money::ZERO
                    } else {
                        Money::from_cents(s.hsa_cents.min(gross.cents()))
                    },
                });
            }
        }
        let home_costs = match &self.home {
            Some(r) => {
                if r.value_cents < 0 || r.basis_cents < 0 || r.mortgage_balance_cents < 0 {
                    return Err("Home amounts cannot be negative.".into());
                }
                if !(0..=3000).contains(&r.mortgage_rate_bp)
                    || !(0..=3000).contains(&r.selling_cost_bp)
                {
                    return Err(
                        "Mortgage rate and selling costs should be between 0 and 30 percent."
                            .into(),
                    );
                }
                fin_plan::housing::yearly_costs(
                    &fin_plan::housing::Home {
                        value: Money::from_cents(r.value_cents),
                        basis: Money::from_cents(r.basis_cents),
                        mortgage_balance: Money::from_cents(r.mortgage_balance_cents),
                        mortgage_rate: r.mortgage_rate_bp as f64 / 10_000.0,
                        mortgage_years_left: r.mortgage_years_left,
                        sell_year: r.sell_year,
                        selling_cost: r.selling_cost_bp as f64 / 10_000.0,
                        replacement_cost: Money::from_cents(r.replacement_cost_cents),
                        rent_after: Money::from_cents(r.rent_after_cents),
                    },
                    filing,
                    year,
                    year + 95 - people.first().map_or(40, |p| age_in(p, today)),
                )
            }
            None => vec![],
        };
        let family_costs = {
            for c in &self.children {
                c.check()?;
            }
            let kids: Vec<fin_plan::family::Child> = self
                .children
                .iter()
                .map(|c| fin_plan::family::Child {
                    birth_year: c.year_born(),
                    childcare: Money::from_cents(c.childcare_cents),
                    college: Money::from_cents(c.college_cents),
                    college_age: c.college_start_age(),
                    college_years: c.college_year_count(),
                })
                .collect();
            let streams_ref = &streams;
            fin_plan::family::yearly_costs(
                &kids,
                filing,
                year,
                year + 95 - people.first().map_or(40, |p| age_in(p, today)),
                |y| {
                    streams_ref
                        .iter()
                        .filter(|s| s.start_year <= y && y <= s.end_year)
                        .map(|s| s.annual_gross)
                        .fold(Money::ZERO, |a, b| a + b)
                },
            )
        };
        let replacement_costs = self.replacement_schedule(today)?.into_iter().map(|o| {
            fin_plan::projection::OneTimeCost {
                year: o.year,
                amount: o.amount,
            }
        });
        // City and county taxes are figured inside the projection, on the year's wages and
        // state taxable income (pensions and withdrawals included).
        let locality = match self.locality.as_deref().filter(|k| !k.is_empty()) {
            None => None,
            Some(key) => {
                let loc = fin_plan::local::find(key)
                    .ok_or_else(|| format!("Unknown city or county tax: {key}."))?;
                if !loc.state.eq_ignore_ascii_case(&self.state) {
                    return Err(format!(
                        "{} is a {} tax, but the household's state is {}.",
                        loc.name, loc.state, self.state
                    ));
                }
                Some(loc.key.to_string())
            }
        };
        let health_costs = if self.health {
            let costs = match &self.health_detail {
                None => fin_plan::healthcare::HealthCosts::defaults(),
                Some(r) => {
                    if r.pre_65_cents < 0
                        || r.post_65_cents < 0
                        || r.ltc_annual_cents < 0
                        || r.ltc_years < 0
                    {
                        return Err("Healthcare amounts cannot be negative.".into());
                    }
                    if !(0..=1000).contains(&r.excess_inflation_bp)
                        || !(0..=10_000).contains(&r.ltc_chance_bp)
                    {
                        return Err(
                            "Healthcare growth should be 0 to 10 percent and the chance of care 0 to 100 percent."
                                .into(),
                        );
                    }
                    fin_plan::healthcare::HealthCosts {
                        pre_65: Money::from_cents(r.pre_65_cents),
                        out_of_pocket_65_plus: Money::from_cents(r.post_65_cents),
                        excess_inflation: r.excess_inflation_bp as f64 / 10_000.0,
                        ltc: (r.ltc_start_age > 0 && r.ltc_years > 0).then(|| {
                            fin_plan::healthcare::LongTermCare {
                                person: 0,
                                start_age: r.ltc_start_age,
                                years: r.ltc_years,
                                annual_cost: Money::from_cents(r.ltc_annual_cents),
                                chance: r.ltc_chance_bp as f64 / 10_000.0,
                            }
                        }),
                    }
                }
            };
            fin_plan::healthcare::yearly_costs(&costs, &people, year, 95)
        } else {
            vec![]
        };
        // The pre-tax balance is pooled. When the household says who owns it, use that;
        // otherwise assume it follows who earns: each person's share is their share of the
        // household's pay. With no pay, the primary person owns it.
        // A partner's death, when this plan includes it (two adults needed).
        let survivor = self
            .survivor
            .as_ref()
            .filter(|s| s.on && people.len() >= 2)
            .and_then(|s| s.to_engine(&people, &self.children));
        let traditional_split =
            if let (Some(bp), true) = (self.traditional_first_bp, people.len() >= 2) {
                let first = bp.clamp(0, 10_000) as f64 / 10_000.0;
                let mut v = vec![0f64; people.len()];
                v[0] = first;
                v[1] = 1.0 - first;
                v
            } else {
                let mut pay = vec![0f64; people.len()];
                for s in &streams {
                    if let Some(slot) = pay.get_mut(s.person) {
                        *slot += s.annual_gross.cents().max(0) as f64;
                    }
                }
                if pay.iter().sum::<f64>() > 0.0 {
                    pay
                } else {
                    vec![]
                }
            };
        let last_year = year + 95 - people.first().map_or(40, |p| age_in(p, today));
        // Student loan payments are costs; forgiveness at the end of an income-driven plan is
        // taxed as income (added after the pre-tax split, which follows pay).
        let (loan_costs, loan_income) =
            crate::student_loans::plan_flows(self, &streams, year, last_year);
        streams.extend(loan_income);
        Ok(PlanInput {
            start_year: year,
            people,
            filing,
            state: self.state.to_ascii_uppercase(),
            accounts: Accounts {
                cash: Money::from_cents(self.cash_cents),
                taxable: Money::from_cents(self.taxable_cents),
                taxable_gain_share: 0.3,
                traditional: Money::from_cents(self.traditional_cents),
                roth: Money::from_cents(self.roth_cents),
            },
            streams,
            social_security: ss,
            annual_spending: Money::from_cents(self.spending_cents),
            one_time_costs: {
                let mut costs: Vec<fin_plan::projection::OneTimeCost> = self
                    .events
                    .iter()
                    .filter(|e| !e.off)
                    .map(|e| fin_plan::projection::OneTimeCost {
                        year: e.year,
                        amount: Money::from_cents(e.cents),
                    })
                    .collect();
                costs.extend(spending_steps(self, year, last_year));
                costs.extend(loan_costs);
                costs.extend(health_costs);
                costs.extend(home_costs);
                costs.extend(family_costs);
                costs.extend(replacement_costs);
                costs
            },
            horizon_age: 95,
            spending_rule: self.spending_rule_value()?,
            withdrawal_order: self.withdrawal_order_value()?,
            roth_conversion: None,
            medicare: self.medicare,
            charity: Money::from_cents(self.giving_cents.max(0)),
            traditional_split,
            locality,
            moved_to: self
                .move_to
                .as_ref()
                .filter(|m| !m.state.eq_ignore_ascii_case(&self.state))
                .map(|m| fin_plan::projection::StateMove {
                    year: m.year,
                    state: m.state.to_ascii_uppercase(),
                }),
            hold: self
                .hold
                .as_ref()
                .map(|h| fin_plan::projection::PotHold {
                    taxable: h.taxable,
                    traditional: h.traditional,
                    roth: h.roth,
                })
                .unwrap_or_default(),
            survivor,
            extra: self.plan_extra(year, last_year)?,
        })
    }
}

impl Household {
    /// The first person's retirement age (65 with nobody entered).
    pub fn retire_age(&self) -> i32 {
        self.people.first().map_or(65, |p| p.retire_age)
    }

    /// The glide path shown when none was entered: the standard one for the retirement age.
    pub fn default_glide(&self) -> GlideRow {
        let p = fin_plan::glide::GlidePath::standard(self.retire_age());
        GlideRow {
            on: false,
            start_stock_bp: (p.start_stock * 10_000.0).round() as i32,
            end_stock_bp: (p.end_stock * 10_000.0).round() as i32,
            start_age: p.start_age,
            end_age: p.end_age,
        }
    }

    /// Glide path, tax-law change and paid-from choices as the engine takes them.
    fn plan_extra(&self, first: i32, last: i32) -> Result<fin_plan::projection::PlanExtra, String> {
        use fin_plan::projection::{PaidFrom, Pot};
        let glide = match self.glide.as_ref().filter(|g| g.on) {
            Some(g) => {
                let path = g.path();
                path.check()?;
                Some(fin_plan::glide::Glide::new(path))
            }
            None => None,
        };
        let tax_law = match self.tax_law.as_ref().filter(|t| t.on) {
            Some(t) => {
                let law = t.law();
                law.check()?;
                Some(law)
            }
            None => None,
        };
        let mut paid_from = vec![];
        for e in self.events.iter().filter(|e| !e.off && e.cents > 0) {
            let Some(src) = e.pay_from.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let pot = Pot::parse(src)
                .ok_or_else(|| format!("{}: choose an account type to pay from.", e.label))?;
            if (first..=last).contains(&e.year) {
                paid_from.push(PaidFrom {
                    year: e.year,
                    amount: Money::from_cents(e.cents),
                    pot,
                });
            }
        }
        Ok(fin_plan::projection::PlanExtra {
            glide,
            tax_law,
            paid_from,
        })
    }
}

/// Everyday spending that changes over time, as yearly differences from the flat amount (the
/// engine spends the flat amount every year and adds these on top; a cut is a negative cost).
fn spending_steps(h: &Household, first: i32, last: i32) -> Vec<fin_plan::projection::OneTimeCost> {
    let sched = schedule_of(
        h.spending_cents,
        h.spending_growth_bp,
        h.spending_limit_cents,
        &h.spending_changes,
    );
    if sched.is_flat() {
        return vec![];
    }
    sched
        .amounts(first, last)
        .into_iter()
        .filter(|(_, a)| a.cents() != h.spending_cents)
        .map(|(year, a)| fin_plan::projection::OneTimeCost {
            year,
            amount: a - Money::from_cents(h.spending_cents),
        })
        .collect()
}

/// A planned one-off event: a cost when `cents` is positive, an untaxed inflow when negative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventRow {
    /// A stable id, so an alternate plan can leave this out or change it. Filled in on save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub label: String,
    pub year: i32,
    pub cents: i64,
    /// Switched off: kept in the list but left out of the plan, to compare with and without.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// Pay a cost from this kind of account first: "cash", "taxable", "traditional" or "roth".
    /// None follows the withdrawal order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pay_from: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OptionRow {
    pub label: String,
    pub value: f64,
    pub likelihood: f64,
    pub probability: f64,
    pub source: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssumptionRow {
    pub key: String,
    pub options: Vec<OptionRow>,
    /// The label in use: the person's pick, else the likeliest option.
    pub active: String,
    pub picked: bool,
}

impl App {
    pub fn household(&self) -> Result<Household, String> {
        self.share_birth_dates_once()?;
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(json) => {
                let mut h = Household::from_json(&json)?;
                // Households saved before people had ids get them once, for good.
                let mut changed = give_ids(&mut h, None);
                // Once: drop the worked example's money that older versions saved as the
                // person's own (see Household::clear_sample_money).
                if self
                    .db
                    .get_setting(SAMPLE_CLEARED_KEY)
                    .map_err(|e| e.to_string())?
                    .is_none()
                {
                    changed |= h.clear_sample_money();
                    self.db
                        .set_setting(SAMPLE_CLEARED_KEY, "1")
                        .map_err(|e| e.to_string())?;
                }
                if changed {
                    let json = serde_json::to_string(&h).map_err(|e| e.to_string())?;
                    self.db.set_setting(KEY, &json).map_err(|e| e.to_string())?;
                }
                Ok(h)
            }
            None => Ok(Household::starter()),
        }
    }

    /// True until the person has entered a plan of their own: nothing saved yet, or a saved
    /// household with no money in it. Screens built on the plan show an empty state asking for
    /// it instead of projecting nothing (or, before 0.8.1, an invented household).
    pub fn plan_needs_setup(&self) -> Result<bool, String> {
        if !self.household_is_saved()? {
            return Ok(true);
        }
        Ok(!self.household()?.has_money())
    }

    /// Whether the person has saved their own household (as opposed to the sample shown first).
    pub fn household_is_saved(&self) -> Result<bool, String> {
        Ok(self
            .db
            .get_setting(KEY)
            .map_err(|e| e.to_string())?
            .is_some())
    }

    pub fn save_household(&self, h: &Household) -> Result<(), String> {
        self.require_edit()?;
        let mut h = h.clone();
        h.state = h.state.to_ascii_uppercase();
        h.validate((self.clock)())?;
        let before = match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(json) => Household::from_json(&json).ok(),
            None => None,
        };
        give_ids(&mut h, before.as_ref());
        let json = serde_json::to_string(&h).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &json).map_err(|e| e.to_string())?;
        // Saved by this version, so it is the person's own: the one-time clean-up of the old
        // example's money must never touch it.
        self.db
            .set_setting(SAMPLE_CLEARED_KEY, "1")
            .map_err(|e| e.to_string())?;
        self.refresh_ai_names();
        Ok(())
    }

    /// Choose an option for one assumption ("" goes back to the likeliest).
    /// Choose an option for one assumption in the plan being viewed.
    pub fn set_pick(&self, key: &str, label: &str) -> Result<Household, String> {
        let mut h = self.viewed_household()?;
        if label.is_empty() {
            h.picks.remove(key);
        } else {
            h.picks.insert(key.to_string(), label.to_string());
        }
        self.save_viewed_household(&h)?;
        self.viewed_household()
    }

    pub fn assumptions(&self) -> Result<Vec<AssumptionRow>, String> {
        let h = self.viewed_household()?;
        let defaults = Assumptions::defaults();
        let mut rows = vec![];
        for key in defaults.keys() {
            let p = defaults.get(key).map_err(|e| e.to_string())?;
            let probs = p.probabilities();
            let picked = h.picks.get(key);
            let active = picked
                .cloned()
                .unwrap_or_else(|| p.options[p.likeliest()].label.clone());
            rows.push(AssumptionRow {
                key: key.to_string(),
                options: p
                    .options
                    .iter()
                    .zip(probs)
                    .map(|(o, pr)| OptionRow {
                        label: o.label.clone(),
                        value: o.value,
                        likelihood: o.likelihood,
                        probability: pr,
                        source: o.source.clone(),
                    })
                    .collect(),
                active,
                picked: picked.is_some(),
            });
        }
        Ok(rows)
    }

    /// The saved household as an engine plan plus its what-if picks.
    /// The plan being viewed (Base or an alternate), ready to run.
    pub fn plan(&self, today: NaiveDate) -> Result<(PlanInput, BTreeMap<String, String>), String> {
        let h = self.viewed_household()?;
        Ok((h.plan_input(today)?, h.picks))
    }
}

/// Give every item in a list a unique id (so an alternate plan can name it), keeping the ids it
/// has. Returns whether any id was given.
pub(crate) fn fill_item_ids<'a>(ids: impl Iterator<Item = &'a mut String>) -> bool {
    let mut seen: Vec<String> = vec![];
    let mut changed = false;
    for id in ids {
        if id.trim().is_empty() || seen.contains(id) {
            *id = new_person_id();
            changed = true;
        }
        seen.push(id.clone());
    }
    changed
}

pub(crate) fn new_item_id() -> String {
    new_person_id()
}

/// A new random person id: 12 hex digits.
fn new_person_id() -> String {
    let mut b = [0u8; 6];
    getrandom::getrandom(&mut b).expect("system randomness");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Give every person a usable, unique id. A person sent without one (a screen that dropped
/// it) keeps the id of whoever stood in the same place before, if that id is still free, but
/// only when nobody was added or removed: otherwise the place no longer says who is who, and
/// a removed person's accounts would pass to whoever moved up. Returns whether anything changed.
fn give_ids(h: &mut Household, before: Option<&Household>) -> bool {
    let mut changed = fill_item_ids(h.streams.iter_mut().map(|s| &mut s.id));
    changed |= fill_item_ids(h.events.iter_mut().map(|e| &mut e.id));
    changed |= fill_item_ids(h.children.iter_mut().map(|c| &mut c.id));
    changed |= fill_item_ids(h.replacements.iter_mut().map(|r| &mut r.id));
    changed |= fill_item_ids(h.student_loans.iter_mut().map(|l| &mut l.id));
    let before = before.filter(|b| b.people.len() == h.people.len());
    let mut seen: Vec<String> = vec![];
    for i in 0..h.people.len() {
        let id = h.people[i].id.trim().to_string();
        let usable = fin_db::owners::Owner::parse(&id)
            .map(|o| o != fin_db::owners::Owner::Joint)
            .unwrap_or(false);
        if usable && !seen.contains(&id) {
            seen.push(id);
            continue;
        }
        let taken_later = |c: &str| h.people.iter().skip(i + 1).any(|p| p.id == c);
        let reuse = before
            .and_then(|b| b.people.get(i))
            .map(|p| p.id.clone())
            .filter(|c| !c.is_empty() && !seen.contains(c) && !taken_later(c));
        let id = reuse.unwrap_or_else(new_person_id);
        h.people[i].id = id.clone();
        seen.push(id);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod id_tests {
    use super::*;

    fn people(ids: &[&str]) -> Household {
        let mut h = Household::sample();
        let p = h.people[0].clone();
        h.people = ids
            .iter()
            .map(|id| PersonRow {
                id: id.to_string(),
                ..p.clone()
            })
            .collect();
        h
    }

    #[test]
    fn missing_bad_and_repeated_ids_are_replaced() {
        let mut h = people(&["", "joint", "a1", "a1"]);
        assert!(give_ids(&mut h, None));
        let ids: Vec<_> = h.people.iter().map(|p| p.id.clone()).collect();
        assert_eq!(ids[2], "a1");
        assert!(ids.iter().all(|i| i.len() == 12 || i == "a1"), "{ids:?}");
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 4);
        assert!(!give_ids(&mut h, None), "nothing more to do");
    }

    #[test]
    fn items_get_unique_ids_and_keep_them() {
        let mut h = Household::sample();
        assert!(give_ids(&mut h, None));
        assert!(h.streams.iter().all(|s| s.id.len() == 12));
        let mut dup = h.streams[0].clone();
        dup.label = "Copy".into();
        h.streams.push(dup);
        assert!(give_ids(&mut h, None), "a copied id is replaced");
        let n = h.streams.len();
        assert_ne!(h.streams[0].id, h.streams[n - 1].id);
        assert!(!give_ids(&mut h, None));
    }

    #[test]
    fn a_person_sent_without_an_id_keeps_the_one_they_had() {
        let before = people(&["aaa", "bbb"]);
        let mut h = people(&["aaa", ""]);
        give_ids(&mut h, Some(&before));
        assert_eq!(h.people[1].id, "bbb");
        // Not when someone else now holds it.
        let mut h = people(&["", "aaa"]);
        give_ids(&mut h, Some(&before));
        assert_ne!(h.people[0].id, "aaa");
        assert_eq!(h.people[1].id, "aaa");
    }

    #[test]
    fn ids_are_not_reused_by_place_when_someone_was_removed() {
        let before = people(&["aaa", "bbb", "ccc"]);
        let mut h = people(&["", ""]);
        give_ids(&mut h, Some(&before));
        assert!(h.people.iter().all(|p| p.id.len() == 12), "fresh ids");
        // Someone sent with their id keeps it.
        let mut h = people(&["aaa", "ccc"]);
        fill_item_ids(h.streams.iter_mut().map(|s| &mut s.id));
        assert!(!give_ids(&mut h, Some(&before)));
    }
}
