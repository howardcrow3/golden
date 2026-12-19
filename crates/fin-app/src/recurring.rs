//! Recurring payments and paychecks, found from the ledger's own history.
//!
//! A payee counts as recurring when it shows up at least three times on a steady rhythm
//! (weekly, every two weeks, monthly, quarterly or yearly) with amounts that stay in the same
//! neighborhood. Groceries and restaurants don't qualify: their gaps are irregular. The
//! point is the list of things that will happen again, with what they cost per year.
use crate::{parse_day, App};
use chrono::Duration;
use fin_core::NaiveDate;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Recurring {
    pub payee: String,
    pub cadence: String,
    /// Typical amount in cents; negative for money out.
    pub typical_cents: i64,
    pub times_seen: usize,
    pub last_seen: String,
    pub next_expected: String,
    /// What it adds up to over a year, same sign as `typical_cents`.
    pub yearly_cents: i64,
    /// "personal" or "business": the side its latest line counts on.
    pub side: String,
    /// The category of its latest line, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The account its latest line is in, and that account's kind ("checking", "retirement"...).
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub account_kind: String,
    /// Regular money in that lands where pay does and that the person hasn't said isn't pay.
    #[serde(default)]
    pub pay: bool,
}

/// Accounts pay lands in. Money showing up in a 401(k), IRA or HSA on a schedule is a
/// contribution, and a credit on a card or loan is a payment or refund: none of them is a
/// paycheck.
pub const PAY_ACCOUNT_KINDS: [&str; 3] = ["checking", "savings", "other"];

/// Money in that comes from investing or savings, not work: dividends, interest, sales, and
/// money taken out of a 529, IRA, 401(k) or another brokerage ("DEPOSIT VGI 529 ACH DEPOSIT").
pub fn looks_like_investing(payee: &str) -> bool {
    let p = payee.to_ascii_lowercase();
    let phrases = [
        "dividend",
        "reinvest",
        "interest",
        "you sold",
        "cap gain",
        "redemption",
        "withdrawal",
        "distribution",
        "rollover",
        "vanguard",
        "fidelity",
        "schwab",
        "brokerage",
        "edward jones",
        "e*trade",
        "etrade",
    ];
    let words = [
        "529", "vgi", "ira", "401k", "hsa", "transfer", "xfer", "trnsfr",
    ];
    phrases.iter().any(|w| p.contains(w))
        || p.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| words.contains(&w))
}

/// Words employers' payroll deposits carry ("MICROSOFT EDIPAYMENT", "ACME PAYROLL").
pub fn looks_like_payroll(payee: &str) -> bool {
    let p = payee.to_ascii_lowercase();
    [
        "payroll",
        "edipayment",
        "edi pymnt",
        "edi payment",
        "salary",
        "direct dep",
        "dir dep",
        "paycheck",
        "paychk",
        "net pay",
        "adp",
        "gusto",
        "paychex",
    ]
    .iter()
    .any(|w| p.contains(w))
}

/// Whether pay can land in this account. Checking and savings, and also a taxable investment
/// (brokerage) account, since a cash management account (Fidelity's, say) takes direct deposit like
/// checking. Retirement and health savings accounts never do.
pub fn pay_lands_in(name: &str, kind: &str) -> bool {
    let k = kind.to_ascii_lowercase();
    if k.is_empty() || PAY_ACCOUNT_KINDS.contains(&k.as_str()) {
        return true;
    }
    let both = format!("{k} {}", name.to_ascii_lowercase());
    let tax_sheltered = [
        "retire", "ira", "401", "403", "457", "hsa", "roth", "pension", "529",
    ]
    .iter()
    .any(|w| both.contains(w));
    !tax_sheltered && (k == "investment" || k.contains("brokerage"))
}

/// Setting: the payees (grouped as `recurring` groups them) the person said are not pay.
const NOT_PAY: &str = "not_pay";

impl Recurring {
    pub fn is_pay(&self) -> bool {
        self.pay
    }
}

/// One line behind a recurring item or a setup figure, with where it came from.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineSource {
    pub id: i64,
    pub day: String,
    pub account: String,
    pub account_kind: String,
    /// The description as the statement or bank printed it.
    pub payee: String,
    pub memo: String,
    pub cents: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// The statement in Documents that prints this line, when one does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement: Option<StatementRef>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementRef {
    pub id: i64,
    pub name: String,
}

/// (day, cents, payee, side, category, line id, account id)
type Seen = (
    NaiveDate,
    i64,
    String,
    fin_db::sides::Side,
    Option<String>,
    i64,
    i64,
);

const CADENCES: [(&str, i64, i64); 7] = [
    ("weekly", 7, 52),
    ("every two weeks", 14, 26),
    // Pay on the 15th and the last day: gaps of 13 to 17 days, a median of 15.
    ("twice a month", 15, 24),
    ("monthly", 30, 12),
    ("quarterly", 91, 4),
    ("twice a year", 182, 2),
    ("yearly", 365, 1),
];

/// Words banks put in front of the merchant ("RECURRING DEBIT CARD PURCHASE NETFLIX"). Left in,
/// they would make every card purchase one payee and hide every subscription behind them.
const LEAD_NOISE: [&str; 24] = [
    "pos",
    "debit",
    "credit",
    "purchase",
    "card",
    "checkcard",
    "visa",
    "mastercard",
    "recurring",
    "payment",
    "pmt",
    "ach",
    "web",
    "online",
    "electronic",
    "preauthorized",
    "withdrawal",
    "bill",
    "autopay",
    "auto",
    "pay",
    "to",
    "dbt",
    "crd",
];

/// "NETFLIX.COM 8005551212" and "Netflix.com 800-555" group together; store numbers are dropped,
/// and so are the bank's own words in front of the name.
fn key_of(payee: &str) -> String {
    let words: Vec<String> = payee
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !w.chars().any(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect();
    let start = words
        .iter()
        .position(|w| !LEAD_NOISE.contains(&w.as_str()))
        .unwrap_or(0);
    words[start..]
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

fn median(v: &mut [i64]) -> i64 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn classify(days: &[(NaiveDate, i64)]) -> Option<(&'static str, i64)> {
    let mut gaps: Vec<i64> = days
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).num_days())
        .collect();
    let m = median(&mut gaps.clone());
    let (name, nominal, per_year) = CADENCES.iter().min_by_key(|(_, n, _)| (n - m).abs())?;
    // Twice-a-month pay (the 15th and the last day, moved for weekends) swings a little more.
    let tol = if *nominal == 15 {
        4
    } else {
        (nominal / 8).max(3)
    };
    if (nominal - m).abs() > tol {
        return None;
    }
    let steady = gaps.iter().filter(|g| (**g - m).abs() <= tol).count();
    gaps.sort_unstable();
    // At least three in four gaps must match the rhythm (one skipped month is forgiven).
    (steady * 4 >= gaps.len() * 3).then_some((*name, *per_year))
}

impl App {
    /// The lines that could be recurring, grouped by payee and by money in or out.
    fn recurring_groups(
        &self,
        from: &str,
        to: &str,
    ) -> Result<BTreeMap<(String, bool), Vec<Seen>>, String> {
        let rows = self
            .db
            .txns_between(parse_day(from)?, parse_day(to)?)
            .map_err(|e| e.to_string())?;
        // A card payment or savings move paired with its other side is not a bill: the
        // purchases it pays for already count, so listing it would count them again. Nor is a
        // purchase cancelled by its refund, or money back for part of one.
        let mut skip: std::collections::HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        skip.extend(self.db.refund_ids().map_err(|e| e.to_string())?);
        skip.extend(self.db.hidden_ids().map_err(|e| e.to_string())?);
        let accounts = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand = self.db.txn_sides().map_err(|e| e.to_string())?;
        let mut groups: BTreeMap<(String, bool), Vec<Seen>> = BTreeMap::new();
        for t in rows {
            let k = key_of(&t.payee);
            if k.is_empty()
                || t.amount.cents() == 0
                || skip.contains(&t.id)
                || t.category.as_deref() == Some(crate::transfers::CATEGORY)
            {
                continue;
            }
            let side = hand
                .get(&t.id)
                .or_else(|| accounts.get(&t.account.0))
                .copied()
                .unwrap_or(fin_db::sides::Side::Personal);
            groups.entry((k, t.amount.cents() > 0)).or_default().push((
                t.day,
                t.amount.cents(),
                t.payee,
                side,
                t.category.clone(),
                t.id,
                t.account.0,
            ));
        }
        Ok(groups)
    }

    /// Recurring payments and income within the window, biggest yearly amount first.
    pub fn recurring(&self, from: &str, to: &str) -> Result<Vec<Recurring>, String> {
        let groups = self.recurring_groups(from, to)?;
        let labels = self.db.account_labels().map_err(|e| e.to_string())?;
        let not_pay = self.not_pay()?;
        let mut out = vec![];
        for ((key, _), mut g) in groups {
            if g.len() < 2 {
                continue;
            }
            g.sort_by_key(|x| x.0);
            // One payment can print as two lines a day or two apart (a mortgage's principal and
            // escrow, "CARRINGTON MORTGAGE SER" and "... SER P"): count them as one.
            let mut merged: Vec<Seen> = vec![];
            for x in g {
                match merged.last_mut() {
                    Some(m) if (x.0 - m.0).num_days() <= 3 => m.1 += x.1,
                    _ => merged.push(x),
                }
            }
            let g = merged;
            if g.len() < 2 {
                continue;
            }
            let days: Vec<(NaiveDate, i64)> = g.iter().map(|x| (x.0, x.1)).collect();
            let Some((cadence, per_year)) = classify(&days) else {
                continue;
            };
            // Three sightings make a rhythm. A bill that comes once or twice a year can't show
            // three in the statements most people have, so two at the right distance do.
            let rare = matches!(cadence, "twice a year" | "yearly");
            if g.len() < 3 && !(rare && g.len() == 2) {
                continue;
            }
            let mut amounts: Vec<i64> = g.iter().map(|x| x.1).collect();
            let typical = median(&mut amounts);
            // Amounts stay within 30% of the typical one (a one-off doesn't)...
            let close = g
                .iter()
                .filter(|x| (x.1 - typical).abs() * 10 <= typical.abs() * 3)
                .count();
            // ...or, for a bill seen four or more times on a steady rhythm, within a third to
            // three times it: power and gas bills swing with the seasons and still recur.
            let seasonal = g.len() >= 4
                && g.iter()
                    .all(|x| x.1.abs() * 3 >= typical.abs() && x.1.abs() <= typical.abs() * 3);
            // Payroll varies with bonuses and stock vests, so its amounts don't have to agree.
            let payroll = typical > 0 && looks_like_payroll(&g.last().unwrap().2);
            if close * 4 < g.len() * 3 && !seasonal && !payroll {
                continue;
            }
            let last = g.last().unwrap();
            let (account, account_kind) = labels.get(&last.6).cloned().unwrap_or_default();
            // Filed as pay (Paycheck, Salary...) by the person or a rule: pay wherever it lands.
            let filed_pay = last
                .4
                .as_deref()
                .is_some_and(crate::categories::is_pay_category);
            // Pay comes at least monthly. Two big deposits half a year apart are something
            // else (a withdrawal, a bonus, a refund) unless they say payroll.
            let often = matches!(
                cadence,
                "weekly" | "every two weeks" | "twice a month" | "monthly"
            );
            let pay = typical > 0
                && (filed_pay
                    || ((often || payroll)
                        && pay_lands_in(&account, &account_kind)
                        && !looks_like_investing(&last.2)))
                && !not_pay.contains(&key);
            let step = CADENCES.iter().find(|c| c.0 == cadence).unwrap().1;
            out.push(Recurring {
                payee: last.2.clone(),
                cadence: cadence.into(),
                typical_cents: typical,
                times_seen: g.len(),
                last_seen: last.0.format("%Y-%m-%d").to_string(),
                next_expected: (last.0 + Duration::days(step))
                    .format("%Y-%m-%d")
                    .to_string(),
                yearly_cents: typical * per_year,
                side: last.3.as_str().to_string(),
                category: last.4.clone(),
                account,
                account_kind,
                pay,
            });
        }
        out.sort_by(|a, b| {
            b.yearly_cents
                .abs()
                .cmp(&a.yearly_cents.abs())
                .then(a.payee.cmp(&b.payee))
        });
        Ok(out)
    }

    /// The lines behind one recurring item (as `recurring` named it), oldest first.
    pub fn recurring_lines(
        &self,
        payee: &str,
        money_in: bool,
        from: &str,
        to: &str,
    ) -> Result<Vec<LineSource>, String> {
        let key = key_of(payee);
        let ids: Vec<i64> = self
            .recurring_groups(from, to)?
            .remove(&(key, money_in))
            .unwrap_or_default()
            .iter()
            .map(|x| x.5)
            .collect();
        self.line_sources(&ids)
    }

    /// These lines with their account and the statement in Documents that prints each one.
    pub fn line_sources(&self, ids: &[i64]) -> Result<Vec<LineSource>, String> {
        let labels = self.db.account_labels().map_err(|e| e.to_string())?;
        let rows = self.db.txns_by_ids(ids).map_err(|e| e.to_string())?;
        let mut out = vec![];
        for t in rows {
            let (account, account_kind) = labels.get(&t.account.0).cloned().unwrap_or_default();
            let statement = self.statement_for(&t, &account)?;
            out.push(LineSource {
                id: t.id,
                day: t.day.format("%Y-%m-%d").to_string(),
                account,
                account_kind,
                payee: t.payee,
                memo: t.memo,
                cents: t.amount.cents(),
                category: t.category,
                statement,
            });
        }
        Ok(out)
    }

    /// The statement a line came from: one that prints its amount, preferring the one for its
    /// account (by the account's last digits), its date and its year. None when no statement
    /// prints the amount: a wrong statement is worse than none.
    fn statement_for(
        &self,
        t: &fin_db::ledger::Txn,
        account: &str,
    ) -> Result<Option<StatementRef>, String> {
        use chrono::Datelike;
        let c = t.amount.cents().abs();
        let plain = format!("{}.{:02}", c / 100, c % 100);
        let mut whole = (c / 100).to_string();
        let mut i = whole.len() as i64 - 3;
        while i > 0 {
            whole.insert(i as usize, ',');
            i -= 3;
        }
        let commas = format!("{whole}.{:02}", c % 100);
        let amounts = if commas == plain {
            vec![plain]
        } else {
            vec![plain, commas]
        };
        let docs = self
            .db
            .documents_for_line(&t.payee, &amounts)
            .map_err(|e| e.to_string())?;
        let digits: String = account
            .split(|ch: char| !ch.is_ascii_digit())
            .rfind(|w| w.len() >= 3)
            .unwrap_or("")
            .to_string();
        let d = t.day;
        let dates = [
            d.format("%m/%d").to_string(),
            format!("{}/{}", d.month(), d.day()),
            d.format("%b %d").to_string().to_lowercase(),
            d.format("%b %-d").to_string().to_lowercase(),
            d.format("%Y-%m-%d").to_string(),
        ];
        let payee = t.payee.to_lowercase();
        let best = docs
            .iter()
            .filter(|doc| amounts.iter().any(|a| doc.3.contains(a.as_str())))
            .map(|doc| {
                let body = doc.3.to_lowercase();
                let name = doc.1.to_lowercase();
                let mut score = 0;
                if !digits.is_empty() && (name.contains(&digits) || body.contains(&digits)) {
                    score += 4;
                }
                if dates.iter().any(|x| body.contains(x.as_str())) {
                    score += 2;
                }
                if doc.2 == Some(d.year()) {
                    score += 1;
                }
                if body.contains(&payee) {
                    score += 1;
                }
                (score, doc)
            })
            // Highest score; on a tie the newest document (the query's order) wins.
            .fold(
                None::<(i32, &(i64, String, Option<i32>, String))>,
                |acc, x| match acc {
                    Some(a) if a.0 >= x.0 => Some(a),
                    _ => Some(x),
                },
            );
        Ok(best.map(|(_, doc)| StatementRef {
            id: doc.0,
            name: doc.1.clone(),
        }))
    }

    fn not_pay(&self) -> Result<std::collections::BTreeSet<String>, String> {
        Ok(self
            .db
            .get_setting(NOT_PAY)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// Say a recurring deposit is not pay (or is after all). It stays in the books; it just
    /// isn't counted as a paycheck in setup and the plan.
    pub fn set_not_pay(&self, payee: &str, not_pay: bool) -> Result<(), String> {
        self.require_edit()?;
        let key = key_of(payee);
        if key.is_empty() {
            return Err("That deposit has no name to go by.".into());
        }
        let mut set = self.not_pay()?;
        if not_pay {
            set.insert(key);
        } else {
            set.remove(&key);
        }
        let json = serde_json::to_string(&set).map_err(|e| e.to_string())?;
        self.db
            .set_setting(NOT_PAY, &json)
            .map_err(|e| e.to_string())
    }
}
