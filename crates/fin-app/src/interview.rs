//! The guided setup interview: six short steps (people, where you live, what you have, what
//! comes in, what goes out, when to stop). Two helpers sit behind it: `interview_prefill`
//! reads what Golden already knows from accounts and statements so most answers are a
//! confirmation, and `preview_household` checks an unsaved household so the screen can show
//! the chance of success changing with each answer.
use crate::balance::is_debt_kind;
use crate::household::Household;
use crate::App;
use fin_plan::params::Picks;
use fin_plan::projection::PlanInput;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Prefill {
    /// Balances by plan bucket, from the accounts in Golden (statements and banks).
    pub cash_cents: i64,
    pub taxable_cents: i64,
    pub traditional_cents: i64,
    pub roth_cents: i64,
    /// Accounts the balances came from, by name and the bucket each went to.
    pub accounts: Vec<PrefillAccount>,
    /// Yearly spending from the last 12 months of statements, if there are any.
    pub spending_cents: Option<i64>,
    pub spending_months: i64,
    /// Debts in Golden (cards, loans, mortgages), as a positive total.
    pub debts_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrefillAccount {
    pub name: String,
    /// "cash", "taxable", "traditional" or "roth".
    pub bucket: String,
    pub cents: i64,
}

/// Which plan bucket an account's balance belongs in, by its kind and name. None for debts
/// and things that aren't savings (a home, a car).
pub fn bucket_of(kind: &str, name: &str) -> Option<&'static str> {
    let k = kind.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    if is_debt_kind(&k) || k == "property" || k == "other" {
        return None;
    }
    let retirement = k.contains("retire")
        || ["401", "403", "ira", "457", "tsp"]
            .iter()
            .any(|w| k.contains(w) || n.contains(w));
    if retirement {
        return Some(if n.contains("roth") {
            "roth"
        } else {
            "traditional"
        });
    }
    if k.contains("invest") || k.contains("brokerage") {
        return Some("taxable");
    }
    if k == "checking" || k == "savings" || k.contains("money market") || k.contains("cd") {
        return Some("cash");
    }
    None
}

impl App {
    /// What Golden already knows that the interview can start from.
    pub fn interview_prefill(&self) -> Result<Prefill, String> {
        let mut p = Prefill {
            cash_cents: 0,
            taxable_cents: 0,
            traditional_cents: 0,
            roth_cents: 0,
            accounts: vec![],
            spending_cents: None,
            spending_months: 0,
            debts_cents: 0,
        };
        for a in self.accounts()? {
            if is_debt_kind(&a.kind) {
                p.debts_cents += a.balance_cents.abs();
                continue;
            }
            let Some(bucket) = bucket_of(&a.kind, &a.name) else {
                continue;
            };
            // An overdrawn account doesn't take savings away from the others here.
            let cents = a.balance_cents.max(0);
            match bucket {
                "cash" => p.cash_cents += cents,
                "taxable" => p.taxable_cents += cents,
                "traditional" => p.traditional_cents += cents,
                _ => p.roth_cents += cents,
            }
            p.accounts.push(PrefillAccount {
                name: a.name,
                bucket: bucket.into(),
                cents,
            });
        }
        let books = self.plan_from_books()?;
        p.spending_cents = books.spending_cents;
        p.spending_months = books.months_with_data;
        Ok(p)
    }

    /// Check an unsaved household and turn it into a plan to run. Nothing is saved.
    pub fn preview_household(&self, h: &Household) -> Result<(PlanInput, Picks), String> {
        let today = (self.clock)();
        let mut h = h.clone();
        h.state = h.state.to_ascii_uppercase();
        h.validate(today)?;
        Ok((h.plan_input(today)?, h.picks.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::bucket_of;

    #[test]
    fn accounts_go_to_the_right_bucket() {
        assert_eq!(bucket_of("checking", "Everyday"), Some("cash"));
        assert_eq!(bucket_of("savings", "Rainy day"), Some("cash"));
        assert_eq!(bucket_of("investment", "Brokerage"), Some("taxable"));
        assert_eq!(bucket_of("retirement", "Work 401(k)"), Some("traditional"));
        assert_eq!(bucket_of("retirement", "Roth IRA"), Some("roth"));
        assert_eq!(bucket_of("investment", "Fidelity IRA"), Some("traditional"));
        assert_eq!(bucket_of("credit", "Visa"), None);
        assert_eq!(bucket_of("loan", "Car loan"), None);
        assert_eq!(bucket_of("property", "Home"), None);
        assert_eq!(bucket_of("other", "2019 Civic"), None);
    }
}
