//! A mortgage's details beyond what Loans needs for the payoff: how it started (amount, first
//! payment, term), the payment split into principal and interest, escrow for property tax and
//! insurance, the home it is on, and the advanced parts (PMI, an adjustable rate, extra
//! payments). From whatever was given, the rest is worked out: any three of balance, rate,
//! payment and months left give the fourth, and the original amount, first payment and term
//! give the payment and the balance it should be at.
//!
//! The details live in the `mortgages` setting, keyed by the debt's account id. The debt's rate,
//! payment (principal and interest plus extra principal) and months left are kept in step in the
//! Loans terms, so the payoff, Pay down and Net worth use them without knowing about mortgages.
use crate::App;
use chrono::Datelike;
use fin_core::NaiveDate;
use fin_plan::mortgage::{
    deductible_interest, interest_limit_cents, schedule, scheduled_balance, solve, Arm,
    LoanNumbers, Mortgage, Solved,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "mortgages";

/// What the person typed about a mortgage. Everything is optional: blanks are worked out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MortgageDetails {
    /// Amount borrowed, in cents.
    pub original_cents: Option<i64>,
    /// Month of the first payment, YYYY-MM.
    pub first_payment: Option<String>,
    /// Length of the loan in months (360 for 30 years).
    pub term_months: Option<i64>,
    /// Yearly rate in hundredths of a percent.
    pub apr_bp: Option<i64>,
    /// Monthly principal and interest.
    pub payment_cents: Option<i64>,
    /// Months left, when the person knows it rather than the start and term.
    pub months_left: Option<i64>,
    /// Monthly property tax and homeowners insurance.
    pub property_tax_cents: i64,
    pub insurance_cents: i64,
    /// Whether the lender collects the tax and insurance with the payment (escrow).
    pub escrowed: bool,
    /// The home (a property account) this mortgage is on.
    pub home_account_id: Option<i64>,
    /// Advanced: monthly PMI, the month it stops if the lender gave one, and the home's price
    /// when bought (PMI stops by law once the balance reaches 78% of it).
    pub pmi_cents: i64,
    pub pmi_until: Option<String>,
    pub home_price_cents: Option<i64>,
    /// Advanced: an adjustable rate.
    pub arm: Option<Arm>,
    /// Advanced: extra principal paid every month.
    pub extra_cents: i64,
    /// Advanced: leave the interest out of the tax estimate (a rental, or the standard deduction).
    pub skip_deduction: bool,
}

/// A new mortgage from Add a debt.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NewMortgage {
    pub name: String,
    /// Owed now, when known; otherwise worked out from the original amount, start and term.
    #[serde(default)]
    pub owed_cents: Option<i64>,
    pub details: MortgageDetails,
    /// A home value to add as a new property when no home was picked.
    #[serde(default)]
    pub new_home_cents: Option<i64>,
}

/// Everything worked out about a mortgage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MortgageSummary {
    pub balance_cents: i64,
    pub apr_bp: i64,
    /// Principal and interest a month.
    pub payment_cents: i64,
    pub months_left: i64,
    /// Which of balance, rate, payment and months left were worked out, not typed.
    pub worked_out: Vec<String>,
    pub payments_made: i64,
    /// Property tax and insurance a month, and the part paid through escrow.
    pub escrow_cents: i64,
    pub pmi_cents: i64,
    pub extra_cents: i64,
    /// What leaves the bank each month: principal and interest, escrow, PMI and extra.
    pub total_payment_cents: i64,
    /// YYYY-MM of the last payment.
    pub payoff_month: Option<String>,
    pub interest_left_cents: i64,
    /// What the extra payment saves, against paying only the scheduled amount.
    pub months_saved: i64,
    pub interest_saved_cents: i64,
    /// YYYY-MM of the last PMI payment.
    pub pmi_ends: Option<String>,
    /// The balance the original amount, start and term say it should be at, when given.
    pub scheduled_balance_cents: Option<i64>,
    pub home_value_cents: Option<i64>,
    pub equity_cents: Option<i64>,
    /// Loan to value, hundredths of a percent.
    pub ltv_bp: Option<i64>,
    /// Adjustable rate: next reset, and the payment after it expected and at the caps.
    pub next_reset: Option<String>,
    pub payment_after_reset_cents: Option<i64>,
    pub worst_payment_cents: Option<i64>,
    /// Interest over the next 12 months, and how much of it is deductible.
    pub year_interest_cents: i64,
    pub year_deductible_cents: i64,
    /// Plain notes: numbers that don't agree, a payment that never clears the loan.
    pub notes: Vec<String>,
    /// False when there wasn't enough to work the loan out.
    pub complete: bool,
}

fn dollars(cents: i64) -> String {
    fin_core::Money::from_cents((cents + 50) / 100 * 100)
        .to_string()
        .trim_end_matches(".00")
        .to_string()
}

fn parse_month(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&format!("{}-01", s.trim()), "%Y-%m-%d").ok()
}

fn month_text(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn add_months(d: NaiveDate, n: i64) -> NaiveDate {
    let total = d.year() as i64 * 12 + d.month0() as i64 + n;
    NaiveDate::from_ymd_opt((total / 12) as i32, (total % 12) as u32 + 1, 1).unwrap_or(d)
}

/// Months from the first payment to `today`: payments already made, counting this month's once
/// its first day has passed.
fn payments_made(first: NaiveDate, today: NaiveDate) -> i64 {
    let months = (today.year() as i64 - first.year() as i64) * 12 + today.month() as i64
        - first.month() as i64;
    (months + 1).max(0)
}

/// Checks typed details before they are saved.
pub fn check(d: &MortgageDetails) -> Result<(), String> {
    let money = |v: Option<i64>, what: &str| match v {
        Some(c) if !(0..=100_000_000_000).contains(&c) => {
            Err(format!("{what} must be zero or more."))
        }
        _ => Ok(()),
    };
    money(d.original_cents, "The original amount")?;
    money(d.payment_cents, "The monthly payment")?;
    money(d.home_price_cents, "The home's price")?;
    money(Some(d.property_tax_cents), "Property tax")?;
    money(Some(d.insurance_cents), "Insurance")?;
    money(Some(d.pmi_cents), "PMI")?;
    money(Some(d.extra_cents), "The extra payment")?;
    if let Some(r) = d.apr_bp {
        if !(0..=10_000).contains(&r) {
            return Err("The interest rate must be between 0% and 100%.".into());
        }
    }
    for (v, what) in [(d.term_months, "The term"), (d.months_left, "Months left")] {
        if let Some(m) = v {
            if !(1..=fin_plan::mortgage::MAX_MONTHS).contains(&m) {
                return Err(format!(
                    "{what} must be between 1 and 600 months (50 years)."
                ));
            }
        }
    }
    for (v, what) in [
        (&d.first_payment, "The first payment"),
        (&d.pmi_until, "The PMI end"),
    ] {
        if let Some(s) = v {
            if !s.trim().is_empty() && parse_month(s).is_none() {
                return Err(format!("{what} needs a month and year."));
            }
        }
    }
    if let Some(a) = &d.arm {
        if a.fixed_months < 0 || a.adjust_every_months < 1 || a.adjust_every_months > 120 {
            return Err(
                "An adjustable rate resets every 1 to 120 months after its fixed years.".into(),
            );
        }
        if !(0..=10_000).contains(&a.expected_bp) || !(0..=10_000).contains(&a.lifetime_cap_bp) {
            return Err("Adjustable rates must be between 0% and 100%.".into());
        }
    }
    Ok(())
}

/// Works out the mortgage from its details, the balance owed now (if known), the home's value
/// and today's date. Pure, so the add form can preview it before anything is saved.
pub fn summarize(
    d: &MortgageDetails,
    owed_cents: Option<i64>,
    home_value_cents: Option<i64>,
    today: NaiveDate,
) -> MortgageSummary {
    let mut s = MortgageSummary::default();
    let first = d.first_payment.as_deref().and_then(parse_month);
    let made = first.map(|f| payments_made(f, today)).unwrap_or(0);
    s.payments_made = made;

    // The scheduled payment and balance from how the loan started.
    let rate = d.apr_bp;
    let from_start = match (d.original_cents, rate, d.term_months) {
        (Some(o), Some(r), Some(t)) if o > 0 => Some((
            fin_plan::mortgage::payment(o, r, t),
            first.and_then(|_| scheduled_balance(o, r, t, made)),
        )),
        _ => None,
    };
    s.scheduled_balance_cents = from_start.and_then(|(_, b)| b);
    let months_left = d.months_left.or_else(|| match (first, d.term_months) {
        (Some(_), Some(t)) => Some((t - made).max(0)),
        _ => None,
    });
    let payment = d
        .payment_cents
        .filter(|p| *p > 0)
        .or(from_start.and_then(|(p, _)| p));
    let balance = owed_cents.filter(|b| *b > 0).or(s.scheduled_balance_cents);

    let mut worked = Vec::new();
    if d.payment_cents.filter(|p| *p > 0).is_none() && payment.is_some() {
        worked.push("payment");
    }
    if owed_cents.filter(|b| *b > 0).is_none() && balance.is_some() {
        worked.push("balance");
    }
    if d.months_left.is_none() && months_left.is_some() {
        worked.push("months left");
    }
    let numbers = LoanNumbers {
        balance_cents: balance,
        apr_bp: rate,
        payment_cents: payment,
        months_left: months_left.filter(|m| *m > 0),
    };
    let solved = match solve(numbers) {
        Some(x) => x,
        None => {
            if months_left == Some(0) && balance.unwrap_or(0) > 0 {
                s.notes.push("The term has already ended, but a balance is still owed. Check the first payment and term.".into());
            } else if balance.is_some() && rate.is_some() && payment.is_some() {
                s.notes.push(
                    "That payment doesn't cover the interest, so the balance would never go down."
                        .into(),
                );
            }
            s.escrow_cents = d.property_tax_cents + d.insurance_cents;
            return s;
        }
    };
    let (n, which) = solved;
    match which {
        Some(Solved::Balance) => worked.push("balance"),
        Some(Solved::Rate) => worked.push("rate"),
        Some(Solved::Payment) => worked.push("payment"),
        Some(Solved::Months) => worked.push("months left"),
        None => {}
    }
    worked.sort();
    worked.dedup();
    s.worked_out = worked.into_iter().map(String::from).collect();
    s.complete = true;
    s.balance_cents = n.balance_cents.unwrap_or(0);
    s.apr_bp = n.apr_bp.unwrap_or(0);
    s.payment_cents = n.payment_cents.unwrap_or(0);
    s.months_left = n.months_left.unwrap_or(0);
    s.escrow_cents = d.property_tax_cents + d.insurance_cents;
    s.extra_cents = d.extra_cents;

    // Balance check against the schedule from the original amount.
    if let (Some(sched), Some(owed)) = (s.scheduled_balance_cents, owed_cents) {
        if owed > 0 && (sched - owed).abs() * 100 > sched.max(1) * 3 {
            let ahead = owed < sched;
            s.notes.push(format!(
                "The original amount, first payment and term say about {} should be owed now, {}. {}",
                dollars(sched),
                if ahead { "more than you owe" } else { "less than you owe" },
                if ahead { "Extra payments you've made would explain it." } else { "Check the rate, start and term, or a missed payment." }
            ));
        }
    }

    // PMI stops at the lender's date, else once the balance reaches 78% of the price paid. With
    // neither, it keeps running and a note asks for one.
    let pmi_months_left = d
        .pmi_until
        .as_deref()
        .and_then(parse_month)
        .map(|end| (payments_made(today, end) - 1).max(0));
    let stop_balance = d.home_price_cents.map(|p| p * 78 / 100);
    let mort = Mortgage {
        balance_cents: s.balance_cents,
        apr_bp: s.apr_bp,
        payment_cents: s.payment_cents,
        months_left: s.months_left,
        extra_cents: d.extra_cents,
        pmi_cents: d.pmi_cents,
        pmi_stop_balance_cents: stop_balance,
        pmi_months_left,
        arm: d.arm,
        payments_made: made,
    };
    let sch = schedule(&mort, false);
    let this_month = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    let pmi_now = sch.months.first().map_or(0, |m| m.pmi_cents);
    s.pmi_cents = pmi_now;
    s.total_payment_cents =
        s.payment_cents + if d.escrowed { s.escrow_cents } else { 0 } + pmi_now + d.extra_cents;
    if sch.months_to_payoff > 0 {
        s.payoff_month = Some(month_text(add_months(this_month, sch.months_to_payoff)));
    } else if !sch.months.is_empty() {
        s.notes
            .push("At this payment the loan isn't paid off within 100 years.".into());
    }
    s.interest_left_cents = sch.interest_cents;
    if d.pmi_cents > 0 {
        s.pmi_ends = sch
            .pmi_ends_after
            .map(|k| month_text(add_months(this_month, k + 1)));
        if stop_balance.is_none() && pmi_months_left.is_none() {
            s.notes.push("Add the home's price when you bought it, or the month PMI ends, to see when it drops off.".into());
        }
    }
    if d.extra_cents > 0 {
        let base = schedule(
            &Mortgage {
                extra_cents: 0,
                ..mort.clone()
            },
            false,
        );
        s.months_saved = (base.months_to_payoff - sch.months_to_payoff).max(0);
        s.interest_saved_cents = (base.interest_cents - sch.interest_cents).max(0);
    }
    if let Some(arm) = &d.arm {
        let next_k = (arm.fixed_months - made).max(0);
        let next_k = if made >= arm.fixed_months && arm.adjust_every_months > 0 {
            let since = made - arm.fixed_months;
            arm.adjust_every_months - since % arm.adjust_every_months
        } else {
            next_k
        };
        if next_k < s.months_left {
            s.next_reset = Some(month_text(add_months(this_month, next_k + 1)));
            s.payment_after_reset_cents = after_reset(&mort, next_k, false);
            s.worst_payment_cents = Some(schedule(&mort, true).max_payment_cents);
        }
    }
    let year: Vec<_> = sch.months.iter().take(12).collect();
    s.year_interest_cents = year.iter().map(|m| m.interest_cents).sum();
    let avg = if year.is_empty() {
        0
    } else {
        year.iter()
            .map(|m| m.balance_cents + m.principal_cents)
            .sum::<i64>()
            / year.len() as i64
    };
    let after_2017 = first.is_none_or(|f| f > NaiveDate::from_ymd_opt(2018, 1, 1).unwrap());
    s.year_deductible_cents = if d.skip_deduction {
        0
    } else {
        deductible_interest(
            s.year_interest_cents,
            avg,
            interest_limit_cents(after_2017, false),
        )
    };
    if let Some(v) = home_value_cents.filter(|v| *v > 0) {
        s.home_value_cents = Some(v);
        s.equity_cents = Some(v - s.balance_cents);
        s.ltv_bp = Some(s.balance_cents * 10_000 / v);
    }
    s
}

/// The principal and interest payment just after the reset `k` months from now.
fn after_reset(m: &Mortgage, k: i64, worst: bool) -> Option<i64> {
    let sch = schedule(m, worst);
    let at = sch.months.get(k as usize)?;
    let bal_before = at.balance_cents + at.principal_cents;
    fin_plan::mortgage::payment(bal_before, at.rate_bp, (m.months_left - k).max(1))
}

impl App {
    pub(crate) fn saved_mortgages(&self) -> Result<BTreeMap<i64, MortgageDetails>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) if !s.is_empty() => serde_json::from_str(&s)
                .map_err(|e| format!("saved mortgage details are unreadable: {e}")),
            _ => Ok(BTreeMap::new()),
        }
    }

    fn store_mortgages(&self, all: &BTreeMap<i64, MortgageDetails>) -> Result<(), String> {
        let json = serde_json::to_string(all).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &json).map_err(|e| e.to_string())
    }

    /// The details saved for a mortgage (empty when none were given yet).
    pub fn mortgage_details(&self, account_id: i64) -> Result<MortgageDetails, String> {
        Ok(self
            .saved_mortgages()?
            .remove(&account_id)
            .unwrap_or_else(|| {
                let mut d = MortgageDetails {
                    escrowed: true,
                    ..Default::default()
                };
                // Start from the Loans terms, so a debt added the short way keeps its numbers.
                if let Ok(Some((name, _))) = self.debt_name(account_id) {
                    if let Some(t) = self.saved_terms().ok().and_then(|t| t.get(&name).copied()) {
                        d.apr_bp = Some(t.apr_bp);
                        d.payment_cents = (t.min_cents > 0).then_some(t.min_cents);
                        d.months_left = t.term_months;
                    }
                }
                d
            }))
    }

    /// The debt account's name and what it owes now (positive), if it is a debt.
    fn debt_name(&self, account_id: i64) -> Result<Option<(String, i64)>, String> {
        Ok(self
            .accounts()?
            .into_iter()
            .find(|a| a.id == account_id)
            .filter(|a| crate::balance::is_debt_kind(&a.kind))
            .map(|a| (a.name, -a.balance_cents)))
    }

    fn home_value(&self, id: Option<i64>) -> Result<Option<i64>, String> {
        let Some(id) = id else { return Ok(None) };
        Ok(self
            .accounts()?
            .into_iter()
            .find(|a| a.id == id && a.kind == "property")
            .map(|a| a.balance_cents))
    }

    /// Homes a mortgage can be linked to: (account id, name, value).
    pub fn homes(&self) -> Result<Vec<(i64, String, i64)>, String> {
        Ok(self
            .accounts()?
            .into_iter()
            .filter(|a| a.kind == "property")
            .map(|a| (a.id, a.name, a.balance_cents))
            .collect())
    }

    /// Works a mortgage out without saving anything, for the add form's preview.
    pub fn preview_mortgage(
        &self,
        d: &MortgageDetails,
        owed_cents: Option<i64>,
        home_value_cents: Option<i64>,
    ) -> Result<MortgageSummary, String> {
        check(d)?;
        let home = match home_value_cents {
            Some(v) => Some(v),
            None => self.home_value(d.home_account_id)?,
        };
        Ok(summarize(d, owed_cents, home, (self.clock)()))
    }

    /// What is worked out about a saved mortgage.
    pub fn mortgage_summary(&self, account_id: i64) -> Result<MortgageSummary, String> {
        let (_, owed) = self
            .debt_name(account_id)?
            .ok_or("That isn't one of your debts.")?;
        let d = self.mortgage_details(account_id)?;
        let home = self.home_value(d.home_account_id)?;
        Ok(summarize(&d, Some(owed), home, (self.clock)()))
    }

    /// Save a mortgage's details as they are edited. With `owed_cents`, the balance is set too,
    /// for a debt typed in by hand (one fed by statements keeps the statements' balance). The
    /// Loans terms follow: rate, principal and interest plus extra, and months left.
    pub fn set_mortgage(
        &self,
        account_id: i64,
        d: &MortgageDetails,
        owed_cents: Option<i64>,
    ) -> Result<MortgageSummary, String> {
        self.require_edit()?;
        check(d)?;
        let acct = self
            .accounts()?
            .into_iter()
            .find(|a| a.id == account_id)
            .filter(|a| crate::balance::is_debt_kind(&a.kind))
            .ok_or("That isn't one of your debts.")?;
        if let Some(h) = d.home_account_id {
            if self.home_value(Some(h))?.is_none() {
                return Err("That home isn't one of your properties.".into());
            }
        }
        if let Some(owed) = owed_cents {
            if owed < 0 {
                return Err("What you owe can't be negative.".into());
            }
            if acct.balance_cents == acct.opening_cents {
                self.set_opening_balance(account_id, -owed)?;
            }
        }
        let mut all = self.saved_mortgages()?;
        all.insert(account_id, d.clone());
        self.store_mortgages(&all)?;
        let s = self.mortgage_summary(account_id)?;
        if s.complete {
            self.save_debt_terms(
                &acct.name,
                s.apr_bp,
                s.payment_cents + d.extra_cents,
                Some(s.months_left),
            )?;
        }
        Ok(s)
    }

    /// Add a mortgage from the full form: the debt, its details, and a new home if a value was
    /// given with no home picked. Returns the new debt's account id.
    pub fn add_mortgage(&self, m: &NewMortgage) -> Result<i64, String> {
        self.require_edit()?;
        check(&m.details)?;
        let today = (self.clock)();
        let s = summarize(&m.details, m.owed_cents, None, today);
        if !s.complete {
            return Err(s.notes.first().cloned().unwrap_or_else(|| {
                "Give what you owe now (or the original amount, first payment and term) and the rate, payment or months left.".into()
            }));
        }
        let mut details = m.details.clone();
        if details.home_account_id.is_none() {
            if let Some(v) = m.new_home_cents.filter(|v| *v > 0) {
                let base = "Home";
                let name = (1..)
                    .map(|i| {
                        if i == 1 {
                            base.to_string()
                        } else {
                            format!("{base} {i}")
                        }
                    })
                    .find(|n| {
                        !self
                            .accounts()
                            .unwrap_or_default()
                            .iter()
                            .any(|a| a.name.eq_ignore_ascii_case(n))
                    })
                    .unwrap_or_else(|| base.to_string());
                self.add_holding(&name, "Property", v)?;
                details.home_account_id = self
                    .accounts()?
                    .into_iter()
                    .find(|a| a.name == name)
                    .map(|a| a.id);
            }
        }
        let id = self.add_debt(&crate::add_accounts::NewDebt {
            name: m.name.clone(),
            kind: "Mortgage".into(),
            owed_cents: s.balance_cents,
            apr_bp: s.apr_bp,
            payment_cents: s.payment_cents + details.extra_cents,
            term_months: Some(s.months_left.clamp(1, 600)),
        })?;
        let mut all = self.saved_mortgages()?;
        all.insert(id, details);
        self.store_mortgages(&all)?;
        Ok(id)
    }

    /// Mortgage interest, PMI and property tax over the next 12 months across all mortgages,
    /// for the tax estimate's itemized deductions.
    pub fn mortgage_tax_year(&self) -> Result<MortgageTax, String> {
        let mut t = MortgageTax::default();
        let accounts = self.accounts()?;
        for (id, d) in self.saved_mortgages()? {
            if !accounts.iter().any(|a| a.id == id) || d.skip_deduction {
                continue;
            }
            let s = self.mortgage_summary(id)?;
            t.interest_cents += s.year_interest_cents;
            t.deductible_interest_cents += s.year_deductible_cents;
            t.pmi_cents += s.pmi_cents * 12;
            t.property_tax_cents += d.property_tax_cents * 12;
            t.mortgages += 1;
        }
        Ok(t)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MortgageTax {
    pub mortgages: i64,
    pub interest_cents: i64,
    pub deductible_interest_cents: i64,
    /// PMI for the year (its deduction phases out with income, so the estimate applies that).
    pub pmi_cents: i64,
    pub property_tax_cents: i64,
}

/// What a mortgage statement filled in, for the form.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementFill {
    /// A name to suggest: the lender, else the property address.
    pub name: String,
    pub owed_cents: Option<i64>,
    pub details: MortgageDetails,
    /// Plain names of what was read, such as "rate" and "escrow".
    pub found: Vec<String>,
    pub notes: Vec<String>,
}

/// Turns a read statement into form details. `today` places months left when only the
/// maturity date is printed.
pub fn fill_from_statement(
    st: &fin_ingest::mortgage_statement::MortgageStatement,
    today: NaiveDate,
) -> StatementFill {
    use fin_ingest::mortgage_statement::term_months;
    let mut f = StatementFill {
        details: MortgageDetails {
            escrowed: st.escrow_cents.is_some(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut found = |what: &str, ok: bool| {
        if ok {
            f.found.push(what.to_string());
        }
    };
    let d = &mut f.details;
    f.owed_cents = st.balance_cents;
    found("balance", st.balance_cents.is_some());
    d.apr_bp = st.apr_bp;
    found("rate", st.apr_bp.is_some());
    d.payment_cents = st.principal_and_interest().filter(|p| *p > 0);
    found("principal and interest", d.payment_cents.is_some());
    d.original_cents = st.original_cents;
    found("amount borrowed", st.original_cents.is_some());
    match (st.first_payment, st.maturity) {
        (Some(first), Some(end)) => {
            d.first_payment = Some(month_text(first));
            d.term_months = term_months(first, end);
        }
        (None, Some(end)) => {
            let next = add_months(
                NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today),
                1,
            );
            d.months_left = term_months(next, end);
        }
        (Some(first), None) => d.first_payment = Some(month_text(first)),
        _ => {}
    }
    found("maturity date", st.maturity.is_some());
    // Tax and insurance: the year-to-date figures scaled to a year when the statement is late
    // enough in the year to say; else the monthly escrow, all as tax until split by hand.
    let month = st.statement_date.unwrap_or(today).month() as i64;
    match (st.ytd_taxes_cents, st.ytd_insurance_cents) {
        (Some(t), Some(i)) if month >= 6 => {
            d.property_tax_cents = t * 12 / month / 12;
            d.insurance_cents = i * 12 / month / 12;
            f.found.push("taxes and insurance".into());
        }
        _ => {
            if let Some(e) = st.escrow_cents {
                d.property_tax_cents = e;
                f.found.push("escrow".into());
                f.notes.push("The statement shows escrow as one amount, so it's all under property tax. Split it if you know the insurance part.".into());
            }
        }
    }
    if let Some(p) = st.pmi_cents {
        d.pmi_cents = p;
        f.found.push("PMI".into());
    }
    if let Some(until) = st.rate_until {
        let fixed = match st.first_payment {
            Some(first) => term_months(first, until).map(|m| m - 1).unwrap_or(60),
            None => 60,
        };
        let rate = st.apr_bp.unwrap_or(0);
        d.arm = Some(Arm {
            fixed_months: fixed.max(0),
            adjust_every_months: 12,
            expected_bp: rate,
            first_cap_bp: 200,
            periodic_cap_bp: 100,
            lifetime_cap_bp: rate + 500,
        });
        f.notes.push(format!(
            "The rate can change from {}. Check the caps and the rate you expect under Advanced.",
            month_text(until)
        ));
    }
    f.name = st
        .lender
        .clone()
        .map(|l| format!("{l} mortgage"))
        .or_else(|| {
            st.property_address
                .clone()
                .map(|a| format!("Mortgage on {a}"))
        })
        .unwrap_or_else(|| "Mortgage".into());
    if f.found.is_empty() {
        f.notes
            .push("No mortgage numbers could be read from that file. Type them in instead.".into());
    }
    f
}

impl App {
    /// Reads a mortgage statement (PDF, scan or photo) and returns what it fills in. Nothing is
    /// saved: the form shows the numbers for the person to check.
    pub fn read_mortgage_statement(&self, bytes: &[u8]) -> Result<StatementFill, String> {
        let text = crate::vault::text_of(bytes, self.ocr.as_deref());
        if text.trim().is_empty() {
            return Err(
                "No text could be read from that file. Try a PDF from your lender's website."
                    .into(),
            );
        }
        let st = fin_ingest::mortgage_statement::read(&text);
        let mut fill = fill_from_statement(&st, (self.clock)());
        if !fin_ingest::mortgage_statement::looks_like_mortgage(&text) && st.found() < 3 {
            fill.notes
                .insert(0, "That doesn't look like a mortgage statement.".into());
        }
        Ok(fill)
    }
}
