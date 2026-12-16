//! Accounts and debts typed in by hand, from the Add an account or asset and Add a debt pickers.
//!
//! A hand-entered account is an ordinary account with a starting balance and no statements, so it
//! counts on Net worth straight away and a statement imported later under the same name joins it.
//! A debt is the same with the balance owed as a negative starting balance, plus its rate, monthly
//! payment and term, so it shows on Loans with a payoff plan.
use crate::App;
use serde::{Deserialize, Serialize};

/// Kinds of hand-entered account that hold money: (label shown, database kind). The label is
/// kept as the account's label, the way hand-entered holdings keep theirs, and shown as its kind.
pub const ACCOUNT_KINDS: [(&str, &str); 7] = [
    ("Checking", "checking"),
    ("Savings", "savings"),
    ("Cash", "other"),
    ("Brokerage", "investment"),
    ("Retirement", "retirement"),
    ("HSA", "investment"),
    ("529 college savings", "investment"),
];

/// Kinds of debt: (label shown, database kind). Every label counts as money owed.
pub const DEBT_KINDS: [(&str, &str); 9] = [
    ("Mortgage", "loan"),
    ("Auto loan", "loan"),
    ("Student loan", "loan"),
    ("Credit card", "credit"),
    ("Personal loan", "loan"),
    ("HELOC", "loan"),
    ("Medical debt", "loan"),
    ("Family loan", "loan"),
    ("Other debt", "loan"),
];

/// Whether `label` is one of the labels hand-entered accounts and debts are kept with.
pub fn is_kind_label(label: &str) -> bool {
    ACCOUNT_KINDS
        .iter()
        .chain(DEBT_KINDS.iter())
        .any(|(l, _)| *l == label)
}

/// A debt as typed into Add a debt.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NewDebt {
    pub name: String,
    /// A label from `DEBT_KINDS`, such as "Mortgage".
    pub kind: String,
    /// What is owed now, in cents (positive).
    pub owed_cents: i64,
    /// Yearly rate in hundredths of a percent: 650 is 6.5%.
    pub apr_bp: i64,
    /// Monthly payment in cents. Zero with a term works it out from the rate and term.
    pub payment_cents: i64,
    /// Months left to pay, when known.
    #[serde(default)]
    pub term_months: Option<i64>,
}

/// The monthly payment that clears `owed_cents` over `months` at `apr_bp`, rounded up to a cent.
pub fn amortized_payment(owed_cents: i64, apr_bp: i64, months: i64) -> Option<i64> {
    if owed_cents <= 0 || months <= 0 || apr_bp < 0 {
        return None;
    }
    let p = owed_cents as f64;
    let n = months as f64;
    let r = apr_bp as f64 / 10_000.0 / 12.0;
    let pay = if r == 0.0 {
        p / n
    } else {
        p * r / (1.0 - (1.0 + r).powf(-n))
    };
    Some(pay.ceil() as i64)
}

/// The (label, database kind) a typed kind names, matched on the label ignoring case.
fn find_kind(
    table: &[(&'static str, &'static str)],
    kind: &str,
) -> Option<(&'static str, &'static str)> {
    let k = kind.trim();
    table
        .iter()
        .find(|(label, _)| label.eq_ignore_ascii_case(k))
        .copied()
}

impl App {
    fn check_new_name(&self, name: &str, example: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(format!("Give it a name, such as \"{example}\"."));
        }
        if name.chars().count() > 80 {
            return Err("Keep the name to 80 characters or fewer.".into());
        }
        if self
            .accounts()?
            .iter()
            .any(|a| a.name.eq_ignore_ascii_case(name))
        {
            return Err(format!(
                "You already have an account or holding called {name}."
            ));
        }
        Ok(name.to_string())
    }

    /// Add an account that holds money, such as savings at a bank with no statements here, at
    /// its balance now. Returns the new account's id.
    pub fn add_manual_account(
        &self,
        name: &str,
        kind: &str,
        balance_cents: i64,
    ) -> Result<i64, String> {
        self.require_edit()?;
        let kind = find_kind(&ACCOUNT_KINDS, kind).ok_or_else(|| {
            format!(
                "Choose one of: {}.",
                ACCOUNT_KINDS.map(|(l, _)| l).join(", ")
            )
        })?;
        if balance_cents < 0 {
            return Err("A balance can't be negative here. Money owed goes in as a debt.".into());
        }
        let name = self.check_new_name(name, "Credit union savings")?;
        let id = self
            .db
            .add_account(&name, kind.1, Some(kind.0), None)
            .map_err(|e| e.to_string())?;
        self.set_opening_balance(id.0, balance_cents)?;
        Ok(id.0)
    }

    /// Add a debt with what is owed now, its rate, payment and term. It counts on Net worth and
    /// shows on Loans with a payoff plan. Returns the new account's id.
    pub fn add_debt(&self, d: &NewDebt) -> Result<i64, String> {
        self.require_edit()?;
        let kind = find_kind(&DEBT_KINDS, &d.kind)
            .ok_or_else(|| format!("Choose one of: {}.", DEBT_KINDS.map(|(l, _)| l).join(", ")))?;
        if d.owed_cents <= 0 {
            return Err("Enter what you owe now, more than zero.".into());
        }
        if !(0..=10_000).contains(&d.apr_bp) {
            return Err("The interest rate must be between 0% and 100%.".into());
        }
        if d.payment_cents < 0 {
            return Err("The monthly payment can't be negative.".into());
        }
        if let Some(t) = d.term_months {
            if !(1..=600).contains(&t) {
                return Err("Months left must be between 1 and 600 (50 years).".into());
            }
        }
        let payment = match (d.payment_cents, d.term_months) {
            (0, Some(t)) => amortized_payment(d.owed_cents, d.apr_bp, t).unwrap_or(0),
            (p, _) => p,
        };
        let name = self.check_new_name(&d.name, "Home mortgage")?;
        let id = self
            .db
            .add_account(&name, kind.1, Some(kind.0), None)
            .map_err(|e| e.to_string())?;
        self.set_opening_balance(id.0, -d.owed_cents)?;
        self.save_debt_terms(&name, d.apr_bp, payment, d.term_months)?;
        Ok(id.0)
    }
}
