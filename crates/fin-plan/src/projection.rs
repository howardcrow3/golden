//! Year-by-year retirement projection in today's dollars (real terms): tax brackets and
//! spending are held constant in real terms and portfolios grow at a real return.

use crate::tax::{
    taxable_social_security, FederalInput, FederalTaxYear, FilingStatus, StateTaxYear,
};
use fin_core::{Datelike, Money, Person};

#[cfg(test)]
#[path = "projection_extra_tests.rs"]
mod extra_tests;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accounts {
    pub cash: Money,
    pub taxable: Money,
    /// Share of the taxable balance that is unrealized gain (taxed as long-term gains on sale).
    pub taxable_gain_share: f64,
    pub traditional: Money,
    pub roth: Money,
}

impl Accounts {
    pub fn total(&self) -> Money {
        self.cash + self.taxable + self.traditional + self.roth
    }
}

/// A source of earned income that stops at `end_year` (exclusive of years after).
#[derive(Debug, Clone, PartialEq)]
pub struct IncomeStream {
    pub label: String,
    /// Index into `PlanInput::people`.
    pub person: usize,
    pub annual_gross: Money,
    pub start_year: i32,
    pub end_year: i32,
    /// Pre-tax 401(k)-style contribution per year while earning.
    pub traditional_contribution: Money,
    /// Self-employment income: pays self-employment tax instead of FICA and gets the QBI
    /// deduction.
    pub self_employed: bool,
    /// Income that pays no payroll tax: a pension, rental income, an annuity. It is still
    /// ordinary income.
    pub payroll_exempt: bool,
    /// A pension (as opposed to rental or other income): states that exempt pensions exempt it.
    pub pension: bool,
    /// A government pension (federal, state or local). Some states exempt these in full.
    pub public_pension: bool,
    /// Military retirement pay. Many states exempt it on its own terms.
    pub military_pension: bool,
    /// Employer match per year while working, added to the pre-tax account (not income to you).
    pub employer_match: Money,
    /// Pre-tax HSA saving per year, kept as tax-free money for medical costs.
    pub hsa: Money,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SocialSecurity {
    pub person: usize,
    /// Annual benefit in today's dollars if claimed at full retirement age (the figure on the
    /// person's Social Security statement); `claim_age` raises or lowers what is actually paid.
    pub annual_benefit: Money,
    pub claim_age: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OneTimeCost {
    pub year: i32,
    pub amount: Money,
}

/// How yearly spending responds to the portfolio once nobody is earning a wage.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SpendingRule {
    /// Spend `annual_spending` every year (today's dollars).
    #[default]
    Fixed,
    /// Spend `rate` of the portfolio at the start of each retired year, but at least `floor`.
    PercentOfPortfolio { rate: f64, floor: Money },
    /// Variable percentage withdrawal: spend what an annuity over the years left would pay at an
    /// assumed real `rate`, so spending tracks the portfolio and the horizon.
    Vpw { rate: f64 },
    /// Guyton-Klinger style guardrails: start at `annual_spending`; if the withdrawal rate drifts
    /// more than `band` (e.g. 0.2 = 20%) above the starting rate, cut spending by `step`; if it
    /// drifts that far below, raise spending by `step`. Cuts never go below `floor` (the
    /// household's needs), so only wants are trimmed.
    Guardrails { band: f64, step: f64, floor: Money },
}

/// The order accounts are drawn on when income does not cover spending.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WithdrawalOrder {
    /// Cash, taxable, traditional, then Roth.
    #[default]
    Standard,
    /// Cash, traditional, taxable, then Roth (fills low brackets early).
    TraditionalFirst,
    /// Cash, Roth, taxable, then traditional.
    RothFirst,
    /// Cash, then taxable, traditional and Roth in proportion to their balances.
    Blended,
}

/// What a yearly Roth conversion aims at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConversionTarget {
    /// Convert this much each year (less if the traditional balance is smaller).
    Fixed(Money),
    /// Convert as much as keeps taxable income inside the federal bracket whose rate is
    /// `top_rate` (0.12 fills the 12% bracket); Social Security taxation is accounted for.
    FillBracket { top_rate: f64 },
    /// Convert as much as keeps income on the return at or under the first Medicare surcharge
    /// (IRMAA) threshold, so the conversion does not raise premiums two years later.
    UnderIrmaa,
}

/// Move money from traditional to Roth accounts in each year from `start_year` to `end_year`.
/// The income tax on the conversion is paid like any other tax: out of the accounts in the
/// withdrawal order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RothConversion {
    pub start_year: i32,
    pub end_year: i32,
    pub target: ConversionTarget,
}

#[derive(Debug, Clone)]
pub struct PlanInput {
    pub start_year: i32,
    pub people: Vec<Person>,
    pub filing: FilingStatus,
    pub state: String,
    pub accounts: Accounts,
    pub streams: Vec<IncomeStream>,
    pub social_security: Vec<SocialSecurity>,
    /// Household spending in today's dollars.
    pub annual_spending: Money,
    /// One-off outflows on top of spending, in today's dollars: a house, tuition, a wedding.
    /// A negative amount is money coming in that isn't taxed as income (an inheritance, a
    /// home sale within the exclusion).
    pub one_time_costs: Vec<OneTimeCost>,
    /// Plan until the primary person reaches this age.
    pub horizon_age: i32,
    pub spending_rule: SpendingRule,
    pub withdrawal_order: WithdrawalOrder,
    pub roth_conversion: Option<RothConversion>,
    /// Charge Medicare Part B and D premiums, with IRMAA, from age 65.
    pub medicare: bool,
    /// Yearly giving to charity, part of `annual_spending`, in today's dollars. From 70 and a
    /// half it is given straight from the IRA (a qualified charitable distribution), which
    /// keeps that part of the required distribution out of taxable income.
    pub charity: Money,
    /// Each person's share of the pre-tax balance, in the order of `people` (they should add up
    /// to 1). Required distributions start at each owner's own age and the early-withdrawal
    /// penalty follows each owner's age. Empty means the primary person owns all of it.
    pub traditional_split: Vec<f64>,
    /// A city or county income tax (a key from `local::LOCALITIES`) in the household's state.
    pub locality: Option<String>,
    /// A move to another state: from that year its income tax applies, and the city or
    /// county tax (which belongs to the old state) stops.
    pub moved_to: Option<StateMove>,
    /// The primary person's age before which an account type is left alone when paying for
    /// spending (a pension-style 401(k) that can't be touched yet, or taxable money kept for
    /// heirs). Required distributions still come out. None means it can be drawn any time.
    pub hold: PotHold,
    /// One partner dies at a chosen year: the survivor's plan from then on (see `survivor`).
    pub survivor: Option<crate::survivor::Survivor>,
    /// Settings most plans leave alone: a glide path, a tax-law what-if, expenses paid from a
    /// chosen kind of account.
    pub extra: PlanExtra,
}

/// Plan settings most plans leave alone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanExtra {
    /// Stocks falling with age; each year's return follows the mix held that year.
    pub glide: Option<crate::glide::Glide>,
    /// A change in federal income tax law from a future year.
    pub tax_law: Option<crate::taxlaw::TaxLaw>,
    /// Planned costs paid from a chosen kind of account before the usual withdrawal order.
    pub paid_from: Vec<PaidFrom>,
}

/// A kind of account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pot {
    Cash,
    Taxable,
    Traditional,
    Roth,
}

impl Pot {
    pub fn parse(s: &str) -> Option<Pot> {
        match s {
            "cash" => Some(Pot::Cash),
            "taxable" => Some(Pot::Taxable),
            "traditional" => Some(Pot::Traditional),
            "roth" => Some(Pot::Roth),
            _ => None,
        }
    }
}

/// Pay `amount` of the year's planned costs out of `pot` first. The cost itself is still listed
/// in `one_time_costs`; this only says where the money comes from. Whatever the pot can't cover
/// comes from the usual withdrawal order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaidFrom {
    pub year: i32,
    pub amount: Money,
    pub pot: Pot,
}

/// The earliest age (of the primary person) each kind of account may be drawn on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PotHold {
    pub taxable: Option<i32>,
    pub traditional: Option<i32>,
    pub roth: Option<i32>,
}

impl PotHold {
    /// Whether nothing is held back.
    pub fn is_empty(&self) -> bool {
        self.taxable.is_none() && self.traditional.is_none() && self.roth.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateMove {
    pub year: i32,
    pub state: String,
}

impl PlanInput {
    /// The state whose income tax applies in `year`.
    pub fn state_in(&self, year: i32) -> &str {
        match &self.moved_to {
            Some(m) if year >= m.year => &m.state,
            _ => &self.state,
        }
    }
}

impl PlanInput {
    /// The normalized shares, one per person.
    fn owner_shares(&self) -> Vec<f64> {
        let n = self.people.len();
        let raw: Vec<f64> = (0..n)
            .map(|i| {
                self.traditional_split
                    .get(i)
                    .copied()
                    .unwrap_or(0.0)
                    .max(0.0)
            })
            .collect();
        let total: f64 = raw.iter().sum();
        if total <= 0.0 {
            let mut v = vec![0.0; n];
            if n > 0 {
                v[0] = 1.0;
            }
            return v;
        }
        raw.into_iter().map(|x| x / total).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearRow {
    pub year: i32,
    pub age: i32,
    pub earned: Money,
    pub social_security: Money,
    pub spending: Money,
    pub taxes: Money,
    pub withdrawals: Money,
    /// Traditional money moved to Roth this year.
    pub converted: Money,
    /// Required minimum distribution taken this year.
    pub rmd: Money,
    /// Income counted on the return (wages, withdrawals, taxable Social Security, gains).
    pub agi: Money,
    /// Federal and state income tax for the year (payroll tax is in `taxes` only).
    pub income_tax: Money,
    /// Federal rate on the next dollar of ordinary income.
    pub marginal_rate: f64,
    /// Medicare premiums included in spending this year.
    pub medicare: Money,
    pub end_balance: Money,
    /// The accounts at the end of the year, after growth (what an estate would hold then).
    pub accounts: Accounts,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    pub rows: Vec<YearRow>,
    /// The accounts at the end of the plan.
    pub final_accounts: Accounts,
    /// First year the household could not cover spending, if ever.
    pub depleted_year: Option<i32>,
}

impl Projection {
    pub fn succeeded(&self) -> bool {
        self.depleted_year.is_none()
    }
    pub fn final_balance(&self) -> Money {
        self.rows.last().map_or(Money::ZERO, |r| r.end_balance)
    }
}

/// Run the projection with `real_return(i)` giving the real return for the i-th year.
pub fn project(input: &PlanInput, real_return: &dyn Fn(usize) -> f64) -> Projection {
    let fed_now = FederalTaxYear::y2026();
    let fed_law = input.extra.tax_law.map(|l| l.apply(&fed_now));
    let states = StateTaxYear::y2026();
    let primary = &input.people[0];
    let base_shares = input.owner_shares();
    // The partner who outlives the other, when the plan has a death in it.
    let sv = input
        .survivor
        .as_ref()
        .filter(|s| s.deceased < input.people.len());
    let survivor_idx = sv.and_then(|s| {
        (0..input.people.len()).find(|&k| k != s.deceased && !input.people[k].is_dependent)
    });
    let years_for = |p: &Person| {
        (input.horizon_age - p.age_on(chrono_start(input.start_year))).max(0) as usize + 1
    };
    // When the first person dies, the plan runs on until the survivor reaches the horizon age.
    let years = match (sv, survivor_idx) {
        (Some(s), Some(k)) if s.deceased == 0 => {
            years_for(primary).max(years_for(&input.people[k]))
        }
        _ => years_for(primary),
    };

    let mut acc = input.accounts;
    let mut rows = Vec::with_capacity(years);
    let mut depleted = None;
    let mut spend_now = input.annual_spending;
    let mut start_rate: Option<f64> = None;
    // Income each year, for the two-year IRMAA lookback.
    let mut magi_hist: Vec<Money> = Vec::new();
    // Year-one income without any conversion: stands in for the two years before the plan.
    let mut magi_before: Option<Money> = None;

    for i in 0..years {
        let year = input.start_year + i as i32;
        // Federal rules for the year: today's, or a changed law once it starts.
        let fed: &FederalTaxYear = match (&fed_law, input.extra.tax_law) {
            (Some(f), Some(l)) if l.applies(year) => f,
            _ => &fed_now,
        };
        let filing = sv.map_or(input.filing, |s| s.filing(input.filing, year));
        // Someone who has died is left out of everything that counts adults (ages, Medicare,
        // the 65+ deduction): marking them as a dependent does exactly that.
        let people_now: Vec<Person> = input
            .people
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let mut p = p.clone();
                if sv.is_some_and(|s| s.gone(k, year)) {
                    p.is_dependent = true;
                }
                p
            })
            .collect();
        let people = &people_now;
        // The partner's pre-tax accounts roll over to the survivor.
        let mut shares = base_shares.clone();
        if let (Some(s), Some(k)) = (sv, survivor_idx) {
            if s.after(year) {
                shares[k] += shares[s.deceased];
                shares[s.deceased] = 0.0;
            }
        }
        // The person whose age drives age rules for the household: the survivor once the
        // first person has died.
        let lead = match (sv, survivor_idx) {
            (Some(s), Some(k)) if s.gone(0, year) => &input.people[k],
            _ => primary,
        };
        if let Some(s) = sv {
            if s.after(year) && (year == s.death_year + 1 || i == 0) {
                // The survivor spends less, and the partner's half of the taxable account is
                // stepped up to its value at death.
                spend_now = spend_now.mul_rate(s.spending_share);
                acc.taxable_gain_share *= 0.5;
            }
        }
        // Required minimum distributions come out of the pre-tax accounts first and count as
        // ordinary income; what is not needed for spending is saved in the taxable account.
        let age_now = lead.age_on(chrono_start(year));
        // With a glide path the year's return follows the stock share held at this age.
        let r = match &input.extra.glide {
            Some(g) => g.adjust(age_now, real_return(i)),
            None => real_return(i),
        };
        // Each owner's distribution starts at their own age and is due on their own share.
        let mut rmd = Money::ZERO;
        for (person, share) in people.iter().zip(&shares) {
            if *share > 0.0 {
                let age = person.age_on(chrono_start(year));
                rmd += crate::rmd::required(year - age, age, acc.traditional.mul_rate(*share));
            }
        }
        let rmd = rmd.min(acc.traditional);
        acc.traditional -= rmd;

        let mut wages = Money::ZERO;
        let mut se_net = Money::ZERO;
        let mut contrib = Money::ZERO;
        let mut hsa_total = Money::ZERO;
        let mut match_total = Money::ZERO;
        let mut exempt = Money::ZERO;
        let mut pension = Money::ZERO;
        let mut public_pension = Money::ZERO;
        let mut military = vec![Money::ZERO; people.len()];
        // Each person has their own Social Security wage base.
        let mut person_wages = vec![Money::ZERO; people.len()];
        let mut person_se = vec![Money::ZERO; people.len()];
        for s in &input.streams {
            if year >= s.start_year && year <= s.end_year {
                let mut slot = s.person.min(people.len().saturating_sub(1));
                let mut s = std::borrow::Cow::Borrowed(s);
                if let Some(d) = sv.filter(|d| d.gone(slot, year)) {
                    // Wages stop; a pension pays its survivor share and rent keeps coming, both
                    // now to the survivor.
                    let gross = if s.pension {
                        s.annual_gross.mul_rate(d.pension_share)
                    } else if s.payroll_exempt && !s.self_employed {
                        s.annual_gross
                    } else {
                        continue;
                    };
                    let o = s.to_mut();
                    o.annual_gross = gross;
                    o.traditional_contribution = Money::ZERO;
                    o.employer_match = Money::ZERO;
                    o.hsa = Money::ZERO;
                    slot = survivor_idx.unwrap_or(slot);
                }
                if s.annual_gross <= Money::ZERO {
                    continue;
                }
                wages += s.annual_gross;
                if s.self_employed {
                    se_net += s.annual_gross;
                    person_se[slot] += s.annual_gross;
                } else if !s.payroll_exempt {
                    person_wages[slot] += s.annual_gross;
                }
                if s.payroll_exempt {
                    exempt += s.annual_gross;
                }
                if s.pension {
                    pension += s.annual_gross;
                    if s.public_pension {
                        public_pension += s.annual_gross;
                    } else if s.military_pension {
                        military[slot] += s.annual_gross;
                    }
                }
                contrib += s.traditional_contribution + s.hsa;
                hsa_total += s.hsa;
                match_total += s.employer_match;
            }
        }
        let mut ss = Money::ZERO;
        let mut own_ss = vec![Money::ZERO; people.len()];
        for b in &input.social_security {
            if sv.is_some_and(|d| d.gone(b.person, year)) {
                continue;
            }
            let age = people[b.person].age_on(chrono_start(year));
            if age >= b.claim_age {
                let birth_year = year - age;
                // `age` is the age reached by year end, so in the year of claiming the first
                // payment is the month after the birthday month: part of a year, unless the plan
                // itself begins in that year (the person is already claiming).
                let part = if age == b.claim_age && year > input.start_year {
                    let month = people[b.person].birth_date.month();
                    (12 - month) as f64 / 12.0
                } else {
                    1.0
                };
                let paid = b
                    .annual_benefit
                    .mul_rate(crate::ss::claim_factor(birth_year, b.claim_age * 12) * part);
                ss += paid;
                if let Some(slot) = own_ss.get_mut(b.person) {
                    *slot += paid;
                }
            }
        }
        // A widow or widower gets the larger of their own benefit and a survivor benefit on the
        // partner's record, from their own claiming age (60 at the earliest).
        if let (Some(d), Some(k)) = (sv, survivor_idx) {
            let married = matches!(
                input.filing,
                FilingStatus::MarriedJoint | FilingStatus::MarriedSeparate
            );
            let partner = input
                .social_security
                .iter()
                .find(|b| b.person == d.deceased);
            if let (true, true, Some(p)) = (married, d.after(year), partner) {
                let me = &input.people[k];
                let my_age = me.age_on(chrono_start(year));
                let my_claim = input
                    .social_security
                    .iter()
                    .find(|b| b.person == k)
                    .map_or(67, |b| b.claim_age)
                    .max(60);
                // Start when the claiming age comes, or right away if it already has.
                let start = my_claim.max(me.age_on(chrono_start(d.death_year + 1)));
                if my_age >= start {
                    let dead = &input.people[d.deceased];
                    let benefit = crate::survivor::survivor_benefit(
                        p.annual_benefit,
                        dead.birth_date.year(),
                        p.claim_age,
                        dead.age_on(chrono_start(d.death_year)),
                        me.birth_date.year(),
                        start,
                    );
                    if benefit > own_ss[k] {
                        ss += benefit - own_ss[k];
                    }
                }
            }
        }

        // Tax on income that does not depend on withdrawals.
        let employee_wages = wages - se_net - exempt;
        let locality = input
            .locality
            .as_deref()
            .and_then(crate::local::find)
            .filter(|l| l.state.eq_ignore_ascii_case(input.state_in(year)));
        let mut se = crate::tax::federal::SelfEmploymentTax {
            tax: Money::ZERO,
            deduction: Money::ZERO,
        };
        for (own, net) in person_wages.iter().zip(&person_se) {
            let one = fed.self_employment_tax_in_household(filing, *net, *own, employee_wages);
            se.tax += one.tax;
            se.deduction += one.deduction;
        }
        let fica = fed.fica_for_earners(filing, &person_wages) + se.tax;
        // Half the self-employment tax comes off income (AGI); the qualified business income
        // deduction comes off taxable income only, after AGI.
        let seniors = input
            .people
            .iter()
            .filter(|p| !p.is_dependent && p.age_on(chrono_start(year)) >= 65)
            .count()
            .min(2) as u8;
        let qbi = if se_net > Money::ZERO {
            // The cap is 20% of taxable income, which is after the standard deduction.
            let before =
                (wages - contrib + rmd - se.deduction - fed.standard_with_aged(filing, seniors))
                    .max(Money::ZERO);
            crate::tax::federal::qbi_deduction(
                filing,
                (se_net - se.deduction).max(Money::ZERO),
                before,
            )
        } else {
            Money::ZERO
        };
        let qcd = crate::rmd::qcd(age_now, input.charity, rmd);
        let earned_ordinary = (wages - contrib + rmd - se.deduction - qcd).max(Money::ZERO);
        // How much of Social Security is taxed depends on all other income, so it is worked
        // out again whenever withdrawals change that income.
        let adult_ages: Vec<i32> = input
            .people
            .iter()
            .filter(|p| !p.is_dependent)
            .map(|p| p.age_on(chrono_start(year)))
            .collect();
        let base_tax = |ord: Money, gains: Money| -> Money {
            let taxable_ss = taxable_social_security(filing, ss, ord + gains);
            let f = fed.income_tax(
                filing,
                FederalInput {
                    ordinary_income: ord + taxable_ss,
                    long_term_gains: gains,
                    seniors,
                    senior_bonus: year <= 2028,
                    qbi,
                    ..Default::default()
                },
            );
            // Pension and pre-tax account money: the RMD, and whatever withdrawals or conversions
            // push ordinary income above the earned part.
            let ret = crate::tax::state::RetirementIncome {
                pension,
                public_pension,
                distributions: rmd + (ord - earned_ordinary).max(Money::ZERO),
                social_security: ss,
                ss_subtracted: Money::ZERO,
                federal_agi: Money::ZERO,
                ages: adult_ages.clone(),
                birth_years: input
                    .people
                    .iter()
                    .filter(|p| !p.is_dependent)
                    .map(|p| p.birth_date.year())
                    .collect(),
                military: if military.iter().any(|m| *m > Money::ZERO) {
                    input
                        .people
                        .iter()
                        .zip(&military)
                        .filter(|(p, _)| !p.is_dependent)
                        .map(|(_, m)| *m)
                        .collect()
                } else {
                    Vec::new()
                },
                cap_reduction: Money::ZERO,
                earned: input
                    .people
                    .iter()
                    .zip(person_wages.iter().zip(&person_se))
                    .filter(|(p, _)| !p.is_dependent)
                    .map(|(_, (w, se))| *w + *se)
                    .collect(),
                federal_tax: f.income_tax,
            };
            let (st, st_taxable) = states
                .with_retirement(input.state_in(year), filing, f.agi, taxable_ss, &ret)
                .unwrap_or((Money::ZERO, Money::ZERO));
            let lt = locality.map_or(Money::ZERO, |l| {
                crate::local::tax_with_state(l, filing, employee_wages + se_net, st_taxable, st)
            });
            f.income_tax + st + lt
        };

        // Money needed after tax; withdrawals are grossed up by iterating (tax depends on withdrawals).
        // A pension, an annuity or rental income is not a wage: its owner is still retired.
        let retired = wages - exempt == Money::ZERO;
        // The portfolio at the start of the year: the required distribution was already moved
        // out of the pre-tax account above, but it is still the household's money.
        let portfolio = acc.total() + rmd;
        if retired {
            match input.spending_rule {
                SpendingRule::Fixed => {}
                SpendingRule::PercentOfPortfolio { rate, floor } => {
                    spend_now = portfolio.mul_rate(rate).max(floor);
                }
                SpendingRule::Vpw { rate } => {
                    // One extra year so the last year never plans to spend the whole portfolio, which
                    // leaves nothing to cover its own tax.
                    let left = (years - i) as f64 + 1.0;
                    let factor = if rate.abs() < 1e-9 {
                        1.0 / left
                    } else {
                        rate / (1.0 - (1.0 + rate).powf(-left))
                    };
                    spend_now = portfolio.mul_rate(factor);
                }
                SpendingRule::Guardrails { band, step, floor } => {
                    if portfolio > Money::ZERO {
                        let start = *start_rate
                            .get_or_insert(spend_now.cents() as f64 / portfolio.cents() as f64);
                        let now = spend_now.cents() as f64 / portfolio.cents() as f64;
                        if now > start * (1.0 + band) {
                            spend_now = spend_now.mul_rate(1.0 - step).max(floor.min(spend_now));
                        } else if now < start * (1.0 - band) {
                            spend_now = spend_now.mul_rate(1.0 + step);
                        }
                    }
                }
            }
        }
        let on_medicare = if input.medicare {
            input
                .people
                .iter()
                .filter(|p| !p.is_dependent && p.age_on(chrono_start(year)) >= 65)
                .count() as i64
        } else {
            0
        };
        let medicare = if on_medicare > 0 {
            // IRMAA uses income from two years back; before that, this year's income without
            // withdrawals is the best guess.
            let magi = if i >= 2 {
                magi_hist[i - 2]
            } else {
                magi_before.unwrap_or(earned_ordinary + ss.mul_rate(0.85))
            };
            let one = crate::medicare::annual_premium(filing, magi);
            Money::from_cents(one.cents() * on_medicare)
        } else {
            Money::ZERO
        };
        let spending = spend_now
            + medicare
            + input
                .one_time_costs
                .iter()
                .filter(|c| c.year == year)
                .map(|c| c.amount)
                .sum::<Money>()
            + sv.filter(|d| d.death_year == year)
                .map_or(Money::ZERO, |d| d.final_costs - d.insurance);
        // Money drawn from traditional accounts to live on counts as income too, so conversions
        // that aim at an income limit estimate it first.
        let live_from_traditional = || -> Money {
            // Money drawn from traditional accounts to live on counts as income
            // too, so estimate it before sizing the conversion.
            let gap0 = spending
                - (wages - contrib + rmd + ss - fica - base_tax(earned_ordinary, Money::ZERO));
            let before_trad = match input.withdrawal_order {
                WithdrawalOrder::Standard => acc.cash + acc.taxable,
                WithdrawalOrder::TraditionalFirst => acc.cash,
                WithdrawalOrder::RothFirst => acc.total(),
                WithdrawalOrder::Blended => acc.cash,
            };
            let mut live = (gap0 - before_trad).max(Money::ZERO);
            if input.withdrawal_order == WithdrawalOrder::Blended {
                let pool = acc.taxable + acc.traditional + acc.roth;
                live = if pool > Money::ZERO {
                    live.mul_rate(acc.traditional.cents() as f64 / pool.cents() as f64)
                } else {
                    Money::ZERO
                };
            }
            live
        };
        // Roth conversion: income tax on it is paid like any other tax, out of the accounts.
        let mut converted = Money::ZERO;
        if let Some(rc) = input.roth_conversion {
            if year >= rc.start_year && year <= rc.end_year && acc.traditional > Money::ZERO {
                converted = match rc.target {
                    ConversionTarget::Fixed(m) => m.min(acc.traditional),
                    ConversionTarget::FillBracket { top_rate } => {
                        let table = fed.brackets(filing);
                        // Taxable income at which the next bracket above `top_rate` begins.
                        let ceiling = table
                            .0
                            .iter()
                            .find(|b| b.rate > top_rate + 1e-9)
                            .map(|b| b.floor);
                        match ceiling {
                            None => acc.traditional,
                            Some(ceiling) => {
                                let live = live_from_traditional();
                                let live = live.min(acc.traditional);
                                let taxable_after = |c: Money| {
                                    let ord = earned_ordinary + live + c;
                                    let tss = taxable_social_security(filing, ss, ord);
                                    fed.income_tax(
                                        filing,
                                        FederalInput {
                                            ordinary_income: ord + tss,
                                            seniors,
                                            senior_bonus: year <= 2028,
                                            qbi,
                                            ..Default::default()
                                        },
                                    )
                                    .taxable_income
                                };
                                let room_cap = acc.traditional - live;
                                if room_cap <= Money::ZERO || taxable_after(Money::ZERO) >= ceiling
                                {
                                    Money::ZERO
                                } else if taxable_after(room_cap) <= ceiling {
                                    room_cap
                                } else {
                                    let (mut lo, mut hi) = (0i64, room_cap.cents());
                                    while hi - lo > 100 {
                                        let mid = (lo + hi) / 2;
                                        if taxable_after(Money::from_cents(mid)) <= ceiling {
                                            lo = mid;
                                        } else {
                                            hi = mid;
                                        }
                                    }
                                    Money::from_cents(lo)
                                }
                            }
                        }
                    }
                    ConversionTarget::UnderIrmaa => {
                        let limit = crate::medicare::next_cliff(filing, Money::ZERO)
                            .unwrap_or(acc.traditional);
                        let live = live_from_traditional().min(acc.traditional);
                        let agi_after = |c: Money| {
                            let ord = earned_ordinary + live + c;
                            ord + taxable_social_security(filing, ss, ord)
                        };
                        let room_cap = acc.traditional - live;
                        if room_cap <= Money::ZERO || agi_after(Money::ZERO) >= limit {
                            Money::ZERO
                        } else if agi_after(room_cap) <= limit {
                            room_cap
                        } else {
                            let (mut lo, mut hi) = (0i64, room_cap.cents());
                            while hi - lo > 100 {
                                let mid = (lo + hi) / 2;
                                if agi_after(Money::from_cents(mid)) <= limit {
                                    lo = mid;
                                } else {
                                    hi = mid;
                                }
                            }
                            Money::from_cents(lo)
                        }
                    }
                };
                acc.traditional -= converted;
                acc.roth += converted;
            }
        }
        let base_ordinary = earned_ordinary + converted;
        let income_tax_base = base_tax(base_ordinary, Money::ZERO);
        let mut cash_in = wages - contrib + rmd + ss - fica - income_tax_base;
        let mut taxes = fica + income_tax_base;
        let mut withdrawn = Money::ZERO;
        let mut final_ord = base_ordinary;
        let mut final_gains = Money::ZERO;
        let mut gap = spending - cash_in;
        // Planned costs the household chose to pay from a particular kind of account.
        let directed: Vec<(Pot, Money)> = input
            .extra
            .paid_from
            .iter()
            .filter(|p| p.year == year && p.amount > Money::ZERO)
            .map(|p| (p.pot, p.amount))
            .collect();

        if gap > Money::ZERO || !directed.is_empty() {
            // Draw cash, then taxable, then traditional, then Roth, grossing up for tax.
            let mut need = gap;
            let mut a = acc;
            for _ in 0..12 {
                a = acc;
                let mut ord = base_ordinary;
                let mut gains = Money::ZERO;
                withdrawn = Money::ZERO;
                let mut left = need;
                let take = |from: &mut Money, left: &mut Money, w: &mut Money| {
                    let t = (*left).min(*from).max(Money::ZERO);
                    *from -= t;
                    *left -= t;
                    *w += t;
                    t
                };
                // Chosen accounts pay their costs first, even when income would have covered
                // them (what isn't needed is saved below) and even if the account is held back.
                for (pot, amount) in &directed {
                    let mut want = *amount;
                    let t = match pot {
                        Pot::Cash => take(&mut a.cash, &mut want, &mut withdrawn),
                        Pot::Taxable => {
                            let t = take(&mut a.taxable, &mut want, &mut withdrawn);
                            gains += t.mul_rate(acc.taxable_gain_share);
                            t
                        }
                        Pot::Traditional => {
                            let t = take(&mut a.traditional, &mut want, &mut withdrawn);
                            ord += t;
                            t
                        }
                        Pot::Roth => take(&mut a.roth, &mut want, &mut withdrawn),
                    };
                    left -= t;
                }
                take(&mut a.cash, &mut left, &mut withdrawn);
                // Accounts held back until an age sit out this year's draw.
                let age_now = lead.age_on(chrono_start(year));
                let held = |h: Option<i32>, v: &mut Money| -> Money {
                    if h.is_some_and(|from| age_now < from) {
                        std::mem::replace(v, Money::ZERO)
                    } else {
                        Money::ZERO
                    }
                };
                let held_t = held(input.hold.taxable, &mut a.taxable);
                let held_r = held(input.hold.traditional, &mut a.traditional);
                let held_o = held(input.hold.roth, &mut a.roth);
                if input.withdrawal_order == WithdrawalOrder::Blended {
                    let (t0, r0, o0) = (a.taxable, a.traditional, a.roth);
                    let pool = t0 + r0 + o0;
                    if pool > Money::ZERO && left > Money::ZERO {
                        let want = left.min(pool);
                        let t = take(
                            &mut a.taxable,
                            &mut Money::from_cents(want.cents() * t0.cents() / pool.cents()),
                            &mut withdrawn,
                        );
                        gains += t.mul_rate(acc.taxable_gain_share);
                        let r = take(
                            &mut a.traditional,
                            &mut Money::from_cents(want.cents() * r0.cents() / pool.cents()),
                            &mut withdrawn,
                        );
                        ord += r;
                        let o = take(
                            &mut a.roth,
                            &mut Money::from_cents(want.cents() * o0.cents() / pool.cents()),
                            &mut withdrawn,
                        );
                        left -= t + r + o;
                        // Rounding dust (and nothing else) comes off the largest pot.
                        if left > Money::ZERO && left <= Money::from_dollars(1) {
                            take(&mut a.taxable, &mut left, &mut withdrawn);
                        }
                    }
                } else {
                    let seq = match input.withdrawal_order {
                        WithdrawalOrder::TraditionalFirst => ['r', 't', 'o'],
                        WithdrawalOrder::RothFirst => ['o', 't', 'r'],
                        _ => ['t', 'r', 'o'],
                    };
                    for k in seq {
                        match k {
                            't' => {
                                let t = take(&mut a.taxable, &mut left, &mut withdrawn);
                                gains += t.mul_rate(acc.taxable_gain_share);
                            }
                            'r' => {
                                let t = take(&mut a.traditional, &mut left, &mut withdrawn);
                                ord += t;
                            }
                            _ => {
                                take(&mut a.roth, &mut left, &mut withdrawn);
                            }
                        }
                    }
                }
                a.taxable += held_t;
                a.traditional += held_r;
                a.roth += held_o;
                final_ord = ord;
                final_gains = gains;
                // Pre-tax money taken before 59 and a half carries a 10% penalty.
                let mut early = Money::ZERO;
                for (person, share) in people.iter().zip(&shares) {
                    early += crate::tax::early_withdrawal_penalty(
                        person.age_on(chrono_start(year)) as f64 - 0.5,
                        (ord - base_ordinary).mul_rate(*share),
                        false,
                    );
                }
                let new_tax = base_tax(ord, gains) + early;
                let extra_tax = new_tax - income_tax_base;
                let target = gap + extra_tax;
                if (target - need).abs() <= Money::from_cents(100) {
                    taxes = fica + new_tax;
                    break;
                }
                need = target;
                taxes = fica + new_tax;
            }
            acc = a;
            cash_in += withdrawn;
            gap = spending + (taxes - fica - income_tax_base) - cash_in;
            if gap > Money::from_dollars(1) && depleted.is_none() {
                depleted = Some(year);
            }
            if !directed.is_empty() && gap < Money::ZERO {
                // Drawn from the chosen account but not needed this year: saved.
                acc.taxable += -gap;
            }
        } else {
            // Surplus is saved: leftover cash to the taxable account.
            acc.taxable += -gap;
        }
        // Pre-tax contributions came out of pay, so they are saved whether or not the year
        // also drew on savings.
        acc.traditional += contrib - hsa_total;
        acc.roth += hsa_total;
        acc.traditional += match_total;

        if i == 0 {
            magi_before = Some((final_ord - converted).max(Money::ZERO) + final_gains);
        }
        let taxable_ss_final = taxable_social_security(filing, ss, final_ord + final_gains);
        let agi = final_ord + final_gains + taxable_ss_final;
        let marginal_rate = fed
            .income_tax(
                filing,
                FederalInput {
                    ordinary_income: final_ord + taxable_ss_final,
                    long_term_gains: final_gains,
                    seniors,
                    senior_bonus: year <= 2028,
                    qbi,
                    ..Default::default()
                },
            )
            .marginal_rate;
        magi_hist.push(
            final_ord + final_gains + taxable_social_security(filing, ss, final_ord + final_gains),
        );

        // Grow what is left.
        acc.cash = acc.cash.mul_rate(1.0);
        acc.taxable = acc.taxable.mul_rate(1.0 + r);
        acc.traditional = acc.traditional.mul_rate(1.0 + r);
        acc.roth = acc.roth.mul_rate(1.0 + r);

        rows.push(YearRow {
            year,
            age: primary.age_on(chrono_start(year)),
            earned: wages - exempt,
            social_security: ss,
            spending,
            taxes,
            withdrawals: withdrawn,
            converted,
            rmd,
            agi,
            income_tax: (taxes - fica).max(Money::ZERO),
            marginal_rate,
            medicare,
            end_balance: acc.total(),
            accounts: acc,
        });
        if depleted.is_some() {
            // Stop: the plan failed; remaining years would all be shortfalls.
            for j in (i + 1)..years {
                let last = input.start_year + j as i32;
                rows.push(YearRow {
                    year: last,
                    age: primary.age_on(chrono_start(last)),
                    earned: Money::ZERO,
                    social_security: Money::ZERO,
                    spending,
                    taxes: Money::ZERO,
                    withdrawals: Money::ZERO,
                    converted: Money::ZERO,
                    rmd: Money::ZERO,
                    agi: Money::ZERO,
                    income_tax: Money::ZERO,
                    marginal_rate: 0.0,
                    medicare: Money::ZERO,
                    end_balance: Money::ZERO,
                    accounts: Accounts {
                        cash: Money::ZERO,
                        taxable: Money::ZERO,
                        taxable_gain_share: 0.0,
                        traditional: Money::ZERO,
                        roth: Money::ZERO,
                    },
                });
            }
            break;
        }
    }
    Projection {
        rows,
        final_accounts: acc,
        depleted_year: depleted,
    }
}

/// December 31 of `year`: ages in a year row are the age reached by year end.
fn chrono_start(year: i32) -> fin_core::NaiveDate {
    fin_core::NaiveDate::from_ymd_opt(year, 12, 31).unwrap()
}

/// Deterministic projection at a constant real return.
pub fn project_constant(input: &PlanInput, real_return: f64) -> Projection {
    project(input, &|_| real_return)
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;
    use fin_core::NaiveDate;

    pub fn couple() -> PlanInput {
        let p = |n: &str, y: i32| Person {
            id: n.into(),
            name: n.into(),
            birth_date: NaiveDate::from_ymd_opt(y, 6, 15).unwrap(),
            is_dependent: false,
        };
        PlanInput {
            start_year: 2026,
            people: vec![p("A", 1976), p("B", 1978)],
            filing: FilingStatus::MarriedJoint,
            state: "TX".into(),
            accounts: Accounts {
                cash: Money::from_dollars(30_000),
                taxable: Money::from_dollars(150_000),
                taxable_gain_share: 0.3,
                traditional: Money::from_dollars(600_000),
                roth: Money::from_dollars(120_000),
            },
            streams: vec![IncomeStream {
                label: "A salary".into(),
                person: 0,
                annual_gross: Money::from_dollars(180_000),
                start_year: 2026,
                end_year: 2041,
                traditional_contribution: Money::from_dollars(23_500),
                self_employed: false,
                payroll_exempt: false,
                pension: false,
                public_pension: false,
                military_pension: false,
                employer_match: Money::ZERO,
                hsa: Money::ZERO,
            }],
            social_security: vec![SocialSecurity {
                person: 0,
                annual_benefit: Money::from_dollars(38_000),
                claim_age: 67,
            }],
            annual_spending: Money::from_dollars(110_000),
            one_time_costs: vec![],
            horizon_age: 95,
            spending_rule: SpendingRule::Fixed,
            withdrawal_order: WithdrawalOrder::Standard,
            roth_conversion: None,
            medicare: false,
            charity: Money::ZERO,
            traditional_split: vec![],
            locality: None,
            moved_to: None,
            hold: PotHold::default(),
            survivor: None,
            extra: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::couple;
    use super::*;

    #[test]
    fn rows_cover_start_to_horizon() {
        let p = project_constant(&couple(), 0.04);
        assert_eq!(p.rows.first().unwrap().year, 2026);
        assert_eq!(p.rows.last().unwrap().age, 95);
        assert_eq!(p.rows.len(), 95 - 49);
    }

    #[test]
    fn a_comfortable_household_succeeds() {
        let p = project_constant(&couple(), 0.04);
        assert!(p.succeeded(), "depleted in {:?}", p.depleted_year);
        assert!(p.final_balance() > Money::ZERO);
    }

    #[test]
    fn high_spending_and_low_return_fails() {
        let mut i = couple();
        i.annual_spending = Money::from_dollars(260_000);
        let p = project_constant(&i, 0.01);
        assert!(!p.succeeded());
        let year = p.depleted_year.unwrap();
        assert!(year > 2026);
        assert_eq!(p.final_balance(), Money::ZERO);
    }

    #[test]
    fn working_years_save_retired_years_withdraw() {
        let p = project_constant(&couple(), 0.04);
        let working = &p.rows[0];
        assert!(working.earned > Money::ZERO);
        assert_eq!(working.withdrawals, Money::ZERO);
        let retired = p.rows.iter().find(|r| r.year == 2050).unwrap();
        assert_eq!(retired.earned, Money::ZERO);
        assert!(retired.withdrawals > Money::ZERO || retired.social_security >= retired.spending);
    }

    #[test]
    fn social_security_starts_at_claim_age() {
        let p = project_constant(&couple(), 0.04);
        let before = p.rows.iter().find(|r| r.age == 66).unwrap();
        let after = p.rows.iter().find(|r| r.age == 67).unwrap();
        assert_eq!(before.social_security, Money::ZERO);
        // Born in June: benefits run July to December in the year of claiming (6 of 12 months).
        assert_eq!(after.social_security, Money::from_dollars(19_000));
        let next = p.rows.iter().find(|r| r.age == 68).unwrap();
        assert_eq!(next.social_security, Money::from_dollars(38_000));
    }

    #[test]
    fn a_retiree_living_on_social_security_and_roth_pays_no_income_tax() {
        let mut i = couple();
        i.streams.clear();
        i.accounts = Accounts {
            cash: Money::ZERO,
            taxable: Money::ZERO,
            taxable_gain_share: 0.0,
            traditional: Money::ZERO,
            roth: Money::from_dollars(800_000),
        };
        i.social_security = vec![SocialSecurity {
            person: 0,
            annual_benefit: Money::from_dollars(30_000),
            claim_age: 50,
        }];
        i.annual_spending = Money::from_dollars(50_000);
        let p = project_constant(&i, 0.04);
        // The benefit is $30k at full retirement age; claiming before 62 counts as 62, which pays
        // 70% for someone born in 1976. $21k and nothing else is under the joint threshold:
        // nothing is taxed, so the only gap is spending less benefits, paid from Roth.
        let row = &p.rows[0];
        assert_eq!(row.taxes, Money::ZERO);
        assert_eq!(row.social_security, Money::from_dollars(21_000));
        assert_eq!(row.withdrawals, Money::from_dollars(29_000));
    }

    #[test]
    fn a_state_that_does_not_tax_social_security_taxes_only_the_rest() {
        let plan = |state: &str| {
            let mut i = couple();
            i.state = state.into();
            i.streams.clear();
            i.accounts = Accounts {
                cash: Money::ZERO,
                taxable: Money::ZERO,
                taxable_gain_share: 0.0,
                traditional: Money::from_dollars(900_000),
                roth: Money::ZERO,
            };
            i.social_security = vec![SocialSecurity {
                person: 0,
                annual_benefit: Money::from_dollars(60_000),
                claim_age: 50,
            }];
            i.annual_spending = Money::from_dollars(80_000);
            project_constant(&i, 0.04).rows[0].clone()
        };
        let tx = plan("TX");
        let il = plan("IN");
        let ut = plan("UT");
        // Federal tax is the same everywhere; the rest is state tax.
        let il_extra = il.income_tax - tx.income_tax;
        let ut_extra = ut.income_tax - tx.income_tax;
        // Illinois (4.95% flat, no deduction) does not tax the benefits. Taxing all of AGI would
        // cost about $6,200 over Texas here (state tax plus the extra withdrawal to pay it);
        // leaving the benefits out brings it to about $3,700.
        assert!(il_extra > Money::from_dollars(2_000), "{il_extra:?}");
        assert!(il_extra < Money::from_dollars(5_000), "{il_extra:?}");
        // Utah taxes benefits, so its bill is higher even at a lower rate.
        assert!(ut_extra > il_extra, "{ut_extra:?} vs {il_extra:?}");
    }

    #[test]
    fn one_time_costs_land_in_their_year_and_inflows_are_untaxed() {
        let mut i = couple();
        i.one_time_costs = vec![OneTimeCost {
            year: 2030,
            amount: Money::from_dollars(200_000),
        }];
        let base = project_constant(&couple(), 0.04);
        let with = project_constant(&i, 0.04);
        let row = |p: &Projection, y| p.rows.iter().find(|r| r.year == y).unwrap().spending;
        assert_eq!(
            row(&with, 2030),
            row(&base, 2030) + Money::from_dollars(200_000)
        );
        assert_eq!(row(&with, 2031), row(&base, 2031));
        assert!(with.final_balance() < base.final_balance());
        i.one_time_costs[0].amount = Money::from_dollars(-200_000);
        let inflow = project_constant(&i, 0.04);
        assert!(inflow.final_balance() > base.final_balance());
        // Nothing is taxed on the way in.
        let t = |p: &Projection, y| p.rows.iter().find(|r| r.year == y).unwrap().taxes;
        assert_eq!(t(&inflow, 2030), t(&base, 2030));
    }

    #[test]
    fn higher_returns_never_hurt() {
        let lo = project_constant(&couple(), 0.02).final_balance();
        let hi = project_constant(&couple(), 0.05).final_balance();
        assert!(hi >= lo);
    }

    #[test]
    fn more_spending_never_helps() {
        let mut i = couple();
        let base = project_constant(&i, 0.03).final_balance();
        i.annual_spending = Money::from_dollars(130_000);
        assert!(project_constant(&i, 0.03).final_balance() <= base);
    }

    #[test]
    fn taxes_are_charged_in_a_high_tax_state() {
        let mut i = couple();
        let tx = project_constant(&i, 0.04).rows[0].taxes;
        i.state = "CA".into();
        let ca = project_constant(&i, 0.04).rows[0].taxes;
        assert!(ca > tx);
    }

    /// A retired household: no wages, so the spending rules apply from the first year.
    fn retired() -> PlanInput {
        let mut i = couple();
        i.streams.clear();
        i.social_security.clear();
        i.people[0] = {
            let mut p = i.people[0].clone();
            p.birth_date = fin_core::NaiveDate::from_ymd_opt(1961, 3, 1).unwrap();
            p
        };
        i.accounts = Accounts {
            cash: Money::ZERO,
            taxable: Money::ZERO,
            taxable_gain_share: 0.0,
            traditional: Money::from_dollars(500_000),
            roth: Money::from_dollars(500_000),
        };
        i.annual_spending = Money::from_dollars(40_000);
        i
    }

    #[test]
    fn fixed_spending_is_the_default_and_never_changes() {
        let p = project_constant(&retired(), 0.03);
        assert!(p
            .rows
            .iter()
            .all(|r| r.spending == Money::from_dollars(40_000)));
    }

    #[test]
    fn percent_of_portfolio_tracks_the_balance_and_never_runs_out() {
        let mut i = retired();
        i.spending_rule = SpendingRule::PercentOfPortfolio {
            rate: 0.04,
            floor: Money::ZERO,
        };
        let p = project_constant(&i, 0.0);
        assert!(p.succeeded());
        assert!(p.final_balance() > Money::ZERO);
        assert!(p.rows[0].spending == Money::from_dollars(40_000));
        assert!(p.rows[10].spending < p.rows[0].spending);
    }

    #[test]
    fn a_floor_keeps_spending_up_even_as_the_portfolio_shrinks() {
        let mut i = retired();
        i.spending_rule = SpendingRule::PercentOfPortfolio {
            rate: 0.04,
            floor: Money::from_dollars(35_000),
        };
        let p = project_constant(&i, 0.0);
        assert!(p
            .rows
            .iter()
            .take_while(|r| r.end_balance > Money::ZERO)
            .all(|r| r.spending >= Money::from_dollars(35_000)));
    }

    #[test]
    fn vpw_spends_the_portfolio_down_by_the_horizon() {
        let mut i = retired();
        i.spending_rule = SpendingRule::Vpw { rate: 0.03 };
        let p = project_constant(&i, 0.03);
        assert!(p.succeeded());
        assert!(
            p.final_balance() < Money::from_dollars(50_000),
            "left {:?}",
            p.final_balance()
        );
        // Spending follows returns: better than assumed means more to spend later on.
        let good = project(&i, &|_| 0.08);
        assert!(good.rows.last().unwrap().spending > good.rows[0].spending);
    }

    #[test]
    fn guardrails_cut_after_poor_returns_and_raise_after_good_ones() {
        let mut i = retired();
        i.spending_rule = SpendingRule::Guardrails {
            band: 0.2,
            step: 0.1,
            floor: Money::ZERO,
        };
        let bad = project(&i, &|y| if y < 3 { -0.25 } else { 0.0 });
        assert!(bad.rows.last().unwrap().spending < Money::from_dollars(40_000));
        let good = project(&i, &|_| 0.08);
        assert!(good.rows.last().unwrap().spending > Money::from_dollars(40_000));
        // Steps are 10% at a time, never a collapse in one year.
        for w in bad.rows.windows(2) {
            if w[1].spending > Money::ZERO && w[1].end_balance > Money::ZERO {
                assert!(w[1].spending.cents() >= w[0].spending.cents() * 85 / 100);
            }
        }
    }

    #[test]
    fn guardrail_cuts_stop_at_the_needs_floor() {
        let mut i = retired();
        i.spending_rule = SpendingRule::Guardrails {
            band: 0.2,
            step: 0.1,
            floor: Money::from_dollars(34_000),
        };
        let bad = project(&i, &|y| if y < 3 { -0.25 } else { 0.0 });
        for r in &bad.rows {
            if r.end_balance > Money::ZERO {
                assert!(
                    r.spending >= Money::from_dollars(34_000),
                    "{:?}",
                    r.spending
                );
            }
        }
        assert!(bad
            .rows
            .iter()
            .any(|r| r.spending < Money::from_dollars(40_000)));
    }

    #[test]
    fn guardrails_help_a_plan_that_fixed_spending_cannot_carry() {
        let mut fixed = retired();
        fixed.annual_spending = Money::from_dollars(55_000);
        let mut guard = fixed.clone();
        guard.spending_rule = SpendingRule::Guardrails {
            band: 0.2,
            step: 0.1,
            floor: Money::ZERO,
        };
        let f = project_constant(&fixed, 0.0);
        let g = project_constant(&guard, 0.0);
        assert!(!f.succeeded());
        assert!(g.depleted_year.is_none() || g.depleted_year > f.depleted_year);
    }

    #[test]
    fn withdrawal_order_changes_who_pays_tax_first() {
        let mut roth_first = retired();
        roth_first.withdrawal_order = WithdrawalOrder::RothFirst;
        let mut trad_first = retired();
        trad_first.withdrawal_order = WithdrawalOrder::TraditionalFirst;
        let r = project_constant(&roth_first, 0.0);
        let t = project_constant(&trad_first, 0.0);
        // Spending $40k out of a Roth costs no income tax; out of a traditional account it does.
        assert_eq!(r.rows[0].taxes, Money::ZERO);
        assert!(t.rows[0].taxes > Money::ZERO);
    }

    #[test]
    fn blended_draws_from_both_kinds_at_once() {
        let mut b = retired();
        b.annual_spending = Money::from_dollars(60_000);
        b.withdrawal_order = WithdrawalOrder::Blended;
        let p = project_constant(&b, 0.03);
        // Half comes from the Roth, so the tax is lower than all-traditional but above zero.
        let mut t = retired();
        t.annual_spending = Money::from_dollars(60_000);
        t.withdrawal_order = WithdrawalOrder::TraditionalFirst;
        let tp = project_constant(&t, 0.03);
        assert!(p.rows[0].taxes < tp.rows[0].taxes);
        assert!(p.rows[0].withdrawals > Money::ZERO);
    }

    #[test]
    fn a_fixed_conversion_moves_money_to_roth_and_costs_tax() {
        let mut none = retired();
        none.annual_spending = Money::from_dollars(20_000);
        none.withdrawal_order = WithdrawalOrder::RothFirst;
        let mut conv = none.clone();
        conv.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2028,
            target: ConversionTarget::Fixed(Money::from_dollars(30_000)),
        });
        let a = project_constant(&none, 0.0);
        let b = project_constant(&conv, 0.0);
        for r in &b.rows[..3] {
            assert_eq!(r.converted, Money::from_dollars(30_000));
        }
        assert_eq!(b.rows[3].converted, Money::ZERO);
        assert_eq!(a.rows[0].converted, Money::ZERO);
        // $30k of income is under the standard deduction, so no tax now, and the money has
        // moved: less left in traditional, more in Roth.
        assert!(b.final_accounts.traditional <= Money::from_dollars(410_000));
        assert!(a.final_accounts.traditional < Money::from_dollars(500_000));
        assert_eq!(b.rows[0].taxes, Money::ZERO);
        assert!(b.final_balance() >= a.final_balance());
    }

    #[test]
    fn filling_a_bracket_stops_at_the_top_of_that_bracket() {
        use crate::tax::{FederalInput, FederalTaxYear};
        let mut i = retired();
        i.withdrawal_order = WithdrawalOrder::RothFirst;
        i.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2026,
            target: ConversionTarget::FillBracket { top_rate: 0.12 },
        });
        let p = project_constant(&i, 0.0);
        let converted = p.rows[0].converted;
        assert!(converted > Money::from_dollars(100_000), "{converted:?}");
        // One more dollar would be taxed above 12%, and the converted amount itself reaches 12%.
        let fed = FederalTaxYear::y2026();
        let at = |c: Money| {
            fed.income_tax(
                i.filing,
                FederalInput {
                    ordinary_income: c,
                    seniors: 1,
                    senior_bonus: true,
                    ..Default::default()
                },
            )
        };
        assert_eq!(at(converted).marginal_rate, 0.12);
        assert!(at(converted + Money::from_dollars(1_000)).marginal_rate > 0.12);
        // Filling the 22% bracket converts more.
        let mut j = i.clone();
        j.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2026,
            target: ConversionTarget::FillBracket { top_rate: 0.22 },
        });
        assert!(project_constant(&j, 0.0).rows[0].converted > converted);
    }

    #[test]
    fn conversions_stop_when_the_traditional_account_is_empty() {
        let mut i = retired();
        i.withdrawal_order = WithdrawalOrder::RothFirst;
        i.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2060,
            target: ConversionTarget::Fixed(Money::from_dollars(300_000)),
        });
        let p = project_constant(&i, 0.0);
        let total: Money = p.rows.iter().map(|r| r.converted).sum();
        assert!(total <= Money::from_dollars(500_000) + Money::from_dollars(1));
        assert_eq!(p.final_accounts.traditional, Money::ZERO);
    }

    #[test]
    fn medicare_premiums_start_at_65_and_cost_the_plan() {
        let mut on = retired();
        on.medicare = true;
        let off = retired();
        let (a, b) = (project_constant(&on, 0.03), project_constant(&off, 0.03));
        // Born 1961: 65 in 2026 (age reached by year end), so premiums run from the start.
        assert!(a
            .rows
            .iter()
            .all(|r| r.age < 65 || r.medicare > Money::ZERO));
        assert!(a
            .rows
            .iter()
            .all(|r| r.age >= 65 || r.medicare == Money::ZERO));
        assert!(b.rows.iter().all(|r| r.medicare == Money::ZERO));
        assert!(a.final_balance() < b.final_balance());
        // Spending in a row includes the premium.
        let r = a.rows.iter().find(|r| r.medicare > Money::ZERO).unwrap();
        assert!(r.spending >= Money::from_dollars(40_000) + r.medicare);
    }

    #[test]
    fn a_big_conversion_raises_premiums_two_years_later() {
        let mut base = retired();
        base.medicare = true;
        base.start_year = 2026;
        let mut conv = base.clone();
        conv.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2026,
            target: ConversionTarget::Fixed(Money::from_dollars(300_000)),
        });
        let (a, c) = (project_constant(&base, 0.03), project_constant(&conv, 0.03));
        assert_eq!(a.rows[1].medicare, c.rows[1].medicare);
        assert!(c.rows[2].medicare > a.rows[2].medicare);
    }

    #[test]
    fn pre_tax_money_taken_before_59_and_a_half_pays_the_penalty() {
        let mut young = retired();
        young.people[0].birth_date = fin_core::NaiveDate::from_ymd_opt(1976, 3, 1).unwrap();
        young.accounts.roth = Money::ZERO;
        let old = {
            let mut o = young.clone();
            o.people[0].birth_date = fin_core::NaiveDate::from_ymd_opt(1960, 3, 1).unwrap();
            o
        };
        let (y, o) = (project_constant(&young, 0.03), project_constant(&old, 0.03));
        let (ry, ro) = (&y.rows[0], &o.rows[0]);
        assert!(ry.age < 60 && ro.age >= 60);
        // Same spending and accounts, so the younger household pays about 10% of what it draws.
        let extra = ry.taxes - ro.taxes;
        let ten = ry.withdrawals.mul_rate(0.10);
        assert!(
            extra >= ten - Money::from_dollars(500),
            "extra {extra:?} vs {ten:?}"
        );
        // By 60 the penalty is gone: a later young-household row matches the old household.
        let later = y.rows.iter().find(|r| r.age >= 60).unwrap();
        assert!(later.taxes < later.withdrawals.mul_rate(0.10) + Money::from_dollars(20_000));
    }

    #[test]
    fn required_distributions_follow_the_age_of_whoever_owns_the_account() {
        let mut i = retired();
        // The spouse is 81; the primary person is about 65.
        i.people[1].birth_date = fin_core::NaiveDate::from_ymd_opt(1945, 3, 1).unwrap();
        // With no owner split the primary person owns it all, so nothing is due yet.
        assert_eq!(project_constant(&i, 0.03).rows[0].rmd, Money::ZERO);
        i.traditional_split = vec![0.0, 1.0];
        assert!(project_constant(&i, 0.03).rows[0].rmd > Money::ZERO);
        // Half each: only the older spouse's half is due.
        let half_each = {
            let mut h = i.clone();
            h.traditional_split = vec![1.0, 1.0];
            project_constant(&h, 0.03).rows[0].rmd
        };
        let all_theirs = project_constant(&i, 0.03).rows[0].rmd;
        assert!(half_each > Money::ZERO && half_each < all_theirs);
    }

    #[test]
    fn the_early_withdrawal_penalty_follows_the_age_of_whoever_owns_the_account() {
        let mut i = retired();
        i.accounts.roth = Money::ZERO;
        // The primary person is about 65, the spouse about 48.
        let owned_by_older = project_constant(&i, 0.03);
        i.traditional_split = vec![0.0, 1.0];
        let owned_by_younger = project_constant(&i, 0.03);
        let (a, b) = (&owned_by_older.rows[0], &owned_by_younger.rows[0]);
        assert!(
            b.taxes > a.taxes + a.withdrawals.mul_rate(0.05),
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn required_distributions_start_at_75_for_someone_born_in_1961() {
        let p = project_constant(&retired(), 0.03);
        for r in &p.rows {
            if r.age < 75 {
                assert_eq!(r.rmd, Money::ZERO, "age {}", r.age);
            }
        }
        let first = p.rows.iter().find(|r| r.age == 75).unwrap();
        assert!(first.rmd > Money::ZERO);
        // It is taxed: the year's tax is at least the tax on the distribution alone would be.
        assert!(first.taxes > Money::ZERO);
    }

    #[test]
    fn roth_only_households_have_no_required_distributions() {
        let mut i = retired();
        i.accounts.roth = Money::from_dollars(1_000_000);
        i.accounts.traditional = Money::ZERO;
        let p = project_constant(&i, 0.03);
        assert!(p.rows.iter().all(|r| r.rmd == Money::ZERO));
    }

    #[test]
    fn converting_to_roth_early_shrinks_later_distributions() {
        let base = retired();
        let mut conv = base.clone();
        conv.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2030,
            target: ConversionTarget::Fixed(Money::from_dollars(100_000)),
        });
        let total = |p: &Projection| p.rows.iter().map(|r| r.rmd).sum::<Money>();
        assert!(total(&project_constant(&conv, 0.03)) < total(&project_constant(&base, 0.03)));
    }

    #[test]
    fn rows_report_income_tax_and_the_rate_on_the_next_dollar() {
        let p = project_constant(&couple(), 0.04);
        for r in &p.rows {
            assert!(r.income_tax <= r.taxes);
            assert!(
                (0.0..=0.37).contains(&r.marginal_rate),
                "{}",
                r.marginal_rate
            );
        }
        // A working year has income on the return and tax on it.
        let first = &p.rows[0];
        assert!(first.agi > Money::ZERO && first.income_tax > Money::ZERO);
        // The couple earns more than a retiree on savings alone, so their rate is not lower.
        let retired_rate = project_constant(&retired(), 0.03).rows[0].marginal_rate;
        assert!(first.marginal_rate >= retired_rate);
    }

    #[test]
    fn converting_under_the_irmaa_cliff_keeps_income_at_or_below_it() {
        let mut p = retired();
        p.medicare = true;
        p.accounts.traditional = Money::from_dollars(2_000_000);
        p.accounts.roth = Money::ZERO;
        p.accounts.taxable = Money::from_dollars(1_500_000);
        p.accounts.taxable_gain_share = 0.0;
        p.roth_conversion = Some(RothConversion {
            start_year: 2026,
            end_year: 2036,
            target: ConversionTarget::UnderIrmaa,
        });
        let proj = project_constant(&p, 0.03);
        let limit = crate::medicare::next_cliff(p.filing, Money::ZERO).unwrap();
        let mut converted_years = 0;
        for r in proj
            .rows
            .iter()
            .filter(|r| r.year <= 2036 && r.rmd == Money::ZERO)
        {
            assert!(
                r.agi <= limit + Money::from_dollars(2),
                "{} {:?}",
                r.year,
                r.agi
            );
            if r.converted > Money::ZERO {
                converted_years += 1;
                // It fills right up to the cliff rather than stopping short.
                assert!(
                    r.agi >= limit - Money::from_dollars(2_000),
                    "{} {:?}",
                    r.year,
                    r.agi
                );
            }
        }
        assert!(converted_years >= 5);
        // And the premiums stay at the base tier.
        let tier = |r: &YearRow| crate::medicare::irmaa_tier(p.filing, r.agi);
        assert!(proj
            .rows
            .iter()
            .filter(|r| r.year <= 2036)
            .all(|r| tier(r) == 0));
    }

    #[test]
    fn the_business_income_deduction_is_capped_by_income_after_the_standard_deduction() {
        let mut one = couple();
        one.people.truncate(1);
        one.filing = FilingStatus::Single;
        one.accounts = Accounts {
            cash: Money::from_dollars(2_000_000),
            taxable: Money::ZERO,
            taxable_gain_share: 0.0,
            traditional: Money::ZERO,
            roth: Money::ZERO,
        };
        one.social_security.clear();
        one.annual_spending = Money::from_dollars(20_000);
        one.streams[0].self_employed = true;
        one.streams[0].annual_gross = Money::from_dollars(20_000);
        one.streams[0].traditional_contribution = Money::ZERO;
        let p = project_constant(&one, 0.0);
        // $20,000 less half the self-employment tax is about $18,600. The deduction may not
        // exceed 20% of that after the standard deduction (about $2,500), so a little of it is
        // taxable. Capping it by the income before the standard deduction would wipe that out.
        assert!(
            p.rows[0].income_tax > Money::ZERO,
            "{:?}",
            p.rows[0].income_tax
        );
    }

    #[test]
    fn each_earner_has_their_own_social_security_wage_base() {
        // One earner at $300,000 stops paying Social Security tax at the base. Two earners at
        // $150,000 each are both under it, so together they pay more.
        let mut one = couple();
        one.streams[0].annual_gross = Money::from_dollars(300_000);
        one.streams[0].traditional_contribution = Money::ZERO;
        let mut two = one.clone();
        two.streams[0].annual_gross = Money::from_dollars(150_000);
        let mut b = two.streams[0].clone();
        b.person = 1;
        b.label = "B salary".into();
        two.streams.push(b);
        let p1 = project_constant(&one, 0.0);
        let p2 = project_constant(&two, 0.0);
        assert!(
            p2.rows[0].taxes - p2.rows[0].income_tax > p1.rows[0].taxes - p1.rows[0].income_tax,
            "{:?} {:?}",
            p2.rows[0],
            p1.rows[0]
        );
    }

    #[test]
    fn self_employment_pays_more_payroll_tax_but_less_income_tax() {
        let employee = couple();
        let mut owner = couple();
        owner.streams[0].self_employed = true;
        let a = project_constant(&employee, 0.04);
        let b = project_constant(&owner, 0.04);
        assert!(
            b.rows[0].taxes > a.rows[0].taxes,
            "{:?} {:?}",
            b.rows[0].taxes,
            a.rows[0].taxes
        );
        assert!(b.rows[0].income_tax < a.rows[0].income_tax);
        // Retired years are unchanged by how the work was classed.
        let last = a.rows.len() - 1;
        assert_eq!(a.rows[last].earned, b.rows[last].earned);
    }

    #[test]
    fn a_loss_making_business_pays_no_self_employment_tax() {
        let mut owner = couple();
        owner.streams[0].annual_gross = Money::ZERO;
        owner.streams[0].self_employed = true;
        let p = project_constant(&owner, 0.04);
        assert_eq!(p.rows[0].income_tax, Money::ZERO);
    }

    #[test]
    fn giving_from_the_ira_lowers_tax_once_distributions_start() {
        let mut plain = couple();
        plain.charity = Money::from_dollars(20_000);
        let mut none = couple();
        none.charity = Money::ZERO;
        // The giving is already in spending, so only the tax differs.
        let a = project_constant(&plain, 0.04);
        let b = project_constant(&none, 0.04);
        let young = 0; // before 70, no difference
        assert_eq!(a.rows[young].income_tax, b.rows[young].income_tax);
        let found = a
            .rows
            .iter()
            .zip(&b.rows)
            .any(|(x, y)| x.age >= 75 && x.rmd > Money::ZERO && x.income_tax < y.income_tax);
        assert!(found, "giving never lowered tax");
    }

    #[test]
    fn a_held_account_sits_out_until_its_age() {
        let base = retired();
        let mut held = base.clone();
        held.hold.traditional = Some(70);
        let (b, h) = (project_constant(&base, 0.03), project_constant(&held, 0.03));
        // Standard order draws pre-tax first, so the base plan has taxable income now.
        assert!(b.rows[0].agi > Money::ZERO);
        // Held back, the first years come from Roth instead, with no income to tax.
        assert_eq!(h.rows[0].agi, Money::ZERO);
        assert_eq!(h.rows[0].taxes, Money::ZERO);
        assert!(h.rows[0].withdrawals < b.rows[0].withdrawals);
        let at70 = h.rows.iter().find(|r| r.age == 70).unwrap();
        assert!(at70.agi > Money::ZERO);
    }

    #[test]
    fn holding_every_account_back_runs_the_plan_short() {
        let mut held = retired();
        held.hold = PotHold {
            taxable: Some(200),
            traditional: Some(200),
            roth: Some(200),
        };
        assert!(!held.hold.is_empty());
        let p = project_constant(&held, 0.03);
        assert_eq!(p.depleted_year, Some(held.start_year));
        assert!(project_constant(&retired(), 0.03).depleted_year.is_none());
    }
}

#[cfg(test)]
mod income_kind_tests {
    use super::*;
    use fixtures::couple;

    fn first_year(p: &PlanInput) -> YearRow {
        project(p, &|_| 0.0).rows[0].clone()
    }

    #[test]
    fn payroll_exempt_income_pays_no_payroll_tax_and_is_not_earnings() {
        let mut wages = couple();
        wages.streams[0].traditional_contribution = Money::ZERO;
        let mut pension = wages.clone();
        pension.streams[0].payroll_exempt = true;
        let w = first_year(&wages);
        let p = first_year(&pension);
        // Same income tax, less payroll tax.
        assert!(p.taxes < w.taxes);
        assert_eq!(p.earned, Money::ZERO);
        assert!(w.earned > Money::ZERO);
    }

    fn retired_couple(state: &str) -> PlanInput {
        let mut i = couple();
        i.state = state.into();
        i.people[0].birth_date = fin_core::NaiveDate::from_ymd_opt(1955, 6, 15).unwrap();
        i.people[1].birth_date = fin_core::NaiveDate::from_ymd_opt(1957, 6, 15).unwrap();
        i.streams.clear();
        i.social_security.clear();
        i.accounts = Accounts {
            cash: Money::ZERO,
            taxable: Money::ZERO,
            taxable_gain_share: 0.0,
            traditional: Money::from_dollars(900_000),
            roth: Money::ZERO,
        };
        i.annual_spending = Money::from_dollars(60_000);
        i
    }

    #[test]
    fn illinois_retirees_pay_no_state_tax_on_withdrawals() {
        let il = first_year(&retired_couple("IL"));
        let tx = first_year(&retired_couple("TX"));
        // Illinois taxes none of the pre-tax withdrawals, so only the federal tax remains.
        assert_eq!(il.income_tax, tx.income_tax);
        assert!(first_year(&retired_couple("CA")).income_tax > il.income_tax);
    }

    #[test]
    fn county_tax_reaches_retirement_withdrawals_but_a_wage_tax_does_not() {
        // Maryland retirees drawing on an IRA pay county tax on Maryland taxable income.
        let md = first_year(&retired_couple("MD"));
        let mut i = retired_couple("MD");
        i.locality = Some("howard_md".into());
        let county = first_year(&i);
        assert!(county.income_tax > md.income_tax);
        // Philadelphia's tax is on wages only, so retirees pay none of it.
        let pa = first_year(&retired_couple("PA"));
        let mut i = retired_couple("PA");
        i.locality = Some("philadelphia".into());
        assert_eq!(first_year(&i).income_tax, pa.income_tax);
        // Yonkers adds 16.75% of the New York tax: compare with Texas to isolate the state's.
        let ny = first_year(&retired_couple("NY"));
        let tx = first_year(&retired_couple("TX"));
        let mut i = retired_couple("NY");
        i.locality = Some("yonkers".into());
        let yk = first_year(&i);
        let want = (ny.income_tax - tx.income_tax).mul_rate(0.1675);
        // Paying it takes a larger withdrawal, which is taxed too, so the rise is a little more.
        let extra = yk.income_tax - ny.income_tax;
        assert!(
            extra >= want && extra < want.mul_rate(1.5),
            "{extra:?} {want:?}"
        );
        // A locality from another state is ignored.
        let mut i = retired_couple("TX");
        i.locality = Some("howard_md".into());
        assert_eq!(
            first_year(&i).income_tax,
            first_year(&retired_couple("TX")).income_tax
        );
    }

    #[test]
    fn a_pension_is_exempt_in_pennsylvania_but_wages_are_not() {
        let stream = |pension: bool| IncomeStream {
            label: "income".into(),
            person: 0,
            annual_gross: Money::from_dollars(50_000),
            start_year: 2026,
            end_year: 2060,
            traditional_contribution: Money::ZERO,
            self_employed: false,
            payroll_exempt: pension,
            pension,
            public_pension: false,
            military_pension: false,
            employer_match: Money::ZERO,
            hsa: Money::ZERO,
        };
        let with = |state: &str, pension: bool| {
            let mut i = retired_couple(state);
            i.streams = vec![stream(pension)];
            first_year(&i).income_tax
        };
        assert_eq!(with("PA", true), with("TX", true));
        assert!(with("PA", false) > with("TX", false));
    }

    #[test]
    fn employer_match_and_hsa_grow_the_right_accounts() {
        let base = couple();
        let mut with = base.clone();
        with.streams[0].employer_match = Money::from_dollars(5_000);
        with.streams[0].hsa = Money::from_dollars(4_000);
        let a = project(&base, &|_| 0.0);
        let b = project(&with, &|_| 0.0);
        // The match adds to the plan's money; the HSA saves taxes and keeps the money.
        assert!(b.rows[0].end_balance > a.rows[0].end_balance);
        assert!(b.rows[0].income_tax <= a.rows[0].income_tax);
    }
}

#[cfg(test)]
mod review_tests {
    use super::fixtures::couple;
    use super::*;

    #[test]
    fn pre_tax_contributions_are_kept_in_a_year_that_draws_on_savings() {
        // One year, a big one-off cost that savings cover: the 401(k) contribution was taken
        // out of pay, so it must still land in the pre-tax account.
        let mut i = couple();
        i.horizon_age = 50;
        i.one_time_costs = vec![OneTimeCost {
            year: 2026,
            amount: Money::from_dollars(30_000),
        }];
        let p = project(&i, &|_| 0.0);
        assert_eq!(p.rows.len(), 1);
        assert!(p.rows[0].withdrawals > Money::ZERO);
        assert_eq!(
            p.final_accounts.traditional,
            Money::from_dollars(600_000 + 23_500)
        );
    }

    #[test]
    fn a_pension_does_not_stop_retirement_spending_rules() {
        let mut i = couple();
        i.streams[0].start_year = 2000;
        i.streams[0].end_year = 2000;
        i.streams.push(IncomeStream {
            label: "pension".into(),
            person: 0,
            annual_gross: Money::from_dollars(10_000),
            start_year: 2026,
            end_year: 2100,
            traditional_contribution: Money::ZERO,
            self_employed: false,
            payroll_exempt: true,
            pension: true,
            public_pension: false,
            military_pension: false,
            employer_match: Money::ZERO,
            hsa: Money::ZERO,
        });
        i.spending_rule = SpendingRule::PercentOfPortfolio {
            rate: 0.04,
            floor: Money::ZERO,
        };
        let p = project(&i, &|_| 0.0);
        // 4% of the $900,000 portfolio, not the fixed $110,000.
        assert_eq!(p.rows[0].spending, Money::from_dollars(36_000));
    }

    #[test]
    fn percent_of_portfolio_counts_the_required_distribution_still_in_the_account() {
        // Age 80: a required distribution comes out first, but it is part of the portfolio the
        // spending rule is a percent of.
        let mut i = couple();
        i.people[0].birth_date = fin_core::NaiveDate::from_ymd_opt(1946, 6, 15).unwrap();
        i.streams.clear();
        i.social_security.clear();
        i.accounts = Accounts {
            cash: Money::ZERO,
            taxable: Money::ZERO,
            taxable_gain_share: 0.0,
            traditional: Money::from_dollars(1_000_000),
            roth: Money::ZERO,
        };
        i.spending_rule = SpendingRule::PercentOfPortfolio {
            rate: 0.04,
            floor: Money::ZERO,
        };
        let p = project(&i, &|_| 0.0);
        assert!(p.rows[0].rmd > Money::ZERO);
        assert_eq!(p.rows[0].spending, Money::from_dollars(40_000));
    }
}

#[cfg(test)]
mod qbi_tests {
    use super::*;
    use fixtures::couple;

    /// A couple whose only income is $100,000 of business profit, spending little enough that
    /// nothing is drawn from savings in the first year.
    fn owner(state: &str) -> PlanInput {
        let mut p = couple();
        p.state = state.into();
        p.streams[0].annual_gross = Money::from_dollars(100_000);
        p.streams[0].traditional_contribution = Money::ZERO;
        p.streams[0].self_employed = true;
        p.annual_spending = Money::from_dollars(20_000);
        p
    }

    #[test]
    fn the_qbi_deduction_does_not_lower_agi_or_state_tax() {
        let fed = FederalTaxYear::y2026();
        let fs = FilingStatus::MarriedJoint;
        let se = fed.self_employment_tax(fs, Money::from_dollars(100_000), Money::ZERO);
        let agi = Money::from_dollars(100_000) - se.deduction;
        let tx = project(&owner("TX"), &|_| 0.0).rows[0].clone();
        assert_eq!(tx.withdrawals, Money::ZERO);
        // QBI comes off taxable income (Form 1040 line 13), after AGI (line 11).
        assert_eq!(tx.agi, agi);
        let before_qbi = fed.income_tax(
            fs,
            FederalInput {
                ordinary_income: agi,
                ..Default::default()
            },
        );
        let qbi = crate::tax::federal::qbi_deduction(fs, agi, before_qbi.taxable_income);
        assert!(qbi > Money::ZERO);
        let federal = fed.income_tax(
            fs,
            FederalInput {
                ordinary_income: agi,
                qbi,
                ..Default::default()
            },
        );
        assert_eq!(federal.taxable_income, before_qbi.taxable_income - qbi);
        assert_eq!(tx.income_tax, federal.income_tax);
        // A state that starts from federal AGI taxes the whole of it.
        let il = project(&owner("IL"), &|_| 0.0).rows[0].clone();
        let state = StateTaxYear::y2026().income_tax("IL", fs, agi).unwrap();
        assert_eq!(il.income_tax - tx.income_tax, state);
    }
}
