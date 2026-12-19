//! What an investment statement changes in Golden. A brokerage, IRA, HSA or 529 statement names
//! its accounts, what each was worth, what it held and what happened in it; adding one:
//!
//! - matches each account to one already in Golden (same institution and last four digits, or a
//!   name with those digits) or creates it, with its owner when the registration names someone
//!   in the household;
//! - imports its activity through the same import as any statement, so the shared duplicate
//!   checks apply (a line already brought in by Plaid, another statement or by hand is skipped);
//! - sets its value to the statement's ending value and its holdings to the statement's, when
//!   this is the newest statement seen for the account;
//! - lists people it names (owners, beneficiaries, a custodial account's child) who are not in
//!   Settings > Family yet, for the person to add.
//!
//! Every change is recorded, so it can be shown and undone in one step.
use crate::App;
use fin_db::ledger::AccountId;
use fin_ingest::brokerage::{AccountType, InvestmentAccount, InvestmentStatement};
use fin_ingest::holdings::AssetKind;
use fin_plan::investments::{Class, Holding};
use serde::{Deserialize, Serialize};

/// Each statement import's record lives in the setting `statement_import:<id>`.
const PREFIX: &str = "statement_import:";
/// The newest statement's day and value per account: `statement_day:<account id>`.
const DAY_PREFIX: &str = "statement_day:";
/// Payments seen toward a debt Golden has no statement for, as JSON `[["day", cents], ...]`.
pub const PAYMENTS_PREFIX: &str = "account_payments:";

/// What the payments toward a debt look like: the usual amount, how often, and the last one.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentsSeen {
    pub typical_cents: i64,
    pub cadence: String,
    pub count: usize,
    pub last_day: String,
}

/// The usual payment (the median) and its cadence from the gaps between payment days.
pub fn payments_seen(paid: &[(String, i64)]) -> Option<PaymentsSeen> {
    let mut paid: Vec<_> = paid.to_vec();
    paid.sort();
    let last = paid.last()?.0.clone();
    let mut amounts: Vec<i64> = paid.iter().map(|p| p.1).collect();
    amounts.sort();
    let typical = amounts[amounts.len() / 2];
    let days: Vec<fin_core::NaiveDate> = paid
        .iter()
        .filter_map(|p| fin_core::NaiveDate::parse_from_str(&p.0, "%Y-%m-%d").ok())
        .collect();
    let mut gaps: Vec<i64> = days
        .windows(2)
        .map(|w| (w[1] - w[0]).num_days())
        .filter(|g| *g > 0)
        .collect();
    gaps.sort();
    let cadence = match gaps.get(gaps.len() / 2) {
        None => "seen once".to_string(),
        Some(g) if *g <= 9 => "weekly".into(),
        Some(g) if *g <= 18 => "every two weeks".into(),
        Some(g) if *g <= 45 => "monthly".into(),
        Some(g) if *g <= 120 => "quarterly".into(),
        Some(_) => "now and then".into(),
    };
    Some(PaymentsSeen {
        typical_cents: typical,
        cadence,
        count: paid.len(),
        last_day: last,
    })
}

/// An account Golden made from transfers alone, and what it needs: `account_needs_info:<id>`.
pub const NEEDS_INFO_PREFIX: &str = "account_needs_info:";

/// What one statement did to one account.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountChange {
    pub account_id: i64,
    pub name: String,
    /// "Roth IRA", "Brokerage"...
    pub kind: String,
    pub last4: String,
    /// Golden made this account for the statement.
    pub created: bool,
    /// Who it belongs to, when the statement says and they are in the household.
    pub owner: Option<String>,
    /// The ending value the account now shows, and the day it is for (YYYY-MM-DD). None when
    /// a newer statement already set it.
    pub value_cents: Option<i64>,
    pub value_day: Option<String>,
    /// Holdings now listed for this account.
    pub holdings: usize,
    /// Activity lines read, added, and skipped because they were already in Golden.
    pub read: usize,
    pub added: usize,
    pub duplicates: usize,
    /// Activity that couldn't be imported (a closed month), in plain words.
    pub problem: Option<String>,
}

/// Someone a statement names who isn't in Settings > Family.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersonSuggestion {
    pub name: String,
    /// "owner", "joint owner", "beneficiary" or "child".
    pub role: String,
    /// The accounts that name them.
    pub accounts: Vec<String>,
}

/// Everything one statement changed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatementChanges {
    /// Id to undo it with.
    pub id: String,
    pub institution: String,
    pub period_end: Option<String>,
    pub accounts: Vec<AccountChange>,
    pub people: Vec<PersonSuggestion>,
    /// Taken back out with Undo.
    #[serde(default)]
    pub undone: bool,
}

impl StatementChanges {
    /// The part of these changes for one piece of the statement: the accounts whose numbers
    /// it shows, and the people named on them. The undo id stays the whole statement's.
    pub fn for_text(&self, text: &str) -> StatementChanges {
        let shown: Vec<String> = fin_ingest::brokerage::parse(text)
            .map(|s| s.accounts.into_iter().map(|a| a.last4).collect())
            .unwrap_or_default();
        let accounts: Vec<AccountChange> = self
            .accounts
            .iter()
            .filter(|a| shown.contains(&a.last4))
            .cloned()
            .collect();
        let people = self
            .people
            .iter()
            .filter(|p| {
                p.accounts
                    .iter()
                    .any(|l| accounts.iter().any(|a| l.ends_with(&a.last4)))
            })
            .cloned()
            .collect();
        StatementChanges {
            id: self.id.clone(),
            institution: self.institution.clone(),
            period_end: self.period_end.clone(),
            accounts,
            people,
            undone: self.undone,
        }
    }
}

/// What undoing needs: what was made, added, and what was there before.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UndoRecord {
    created_accounts: Vec<i64>,
    added_txns: Vec<i64>,
    /// (account id, opening before).
    openings: Vec<(i64, i64)>,
    /// (account id, statement day before).
    days: Vec<(i64, Option<String>)>,
    /// Holdings before, when any were replaced.
    holdings: Option<Vec<Holding>>,
}

/// "Fidelity Investments" -> "Fidelity"; a name with no extra words stays as it is.
pub(crate) fn short_institution(name: &str) -> String {
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| {
            !matches!(
                w.to_ascii_lowercase().as_str(),
                "investments" | "investment" | "brokerage" | "services" | "llc" | "inc" | "inc."
            )
        })
        .collect();
    if words.is_empty() {
        name.to_string()
    } else {
        words.join(" ")
    }
}

fn db_kind(t: AccountType) -> &'static str {
    if t.is_retirement() {
        "retirement"
    } else {
        "investment"
    }
}

fn class_of(k: AssetKind) -> Class {
    match k {
        AssetKind::Stock => Class::Stock,
        AssetKind::Bond => Class::Bond,
        AssetKind::Cash => Class::Cash,
        AssetKind::Other => Class::Other,
    }
}

fn same_name(a: &str, b: &str) -> bool {
    let words = |s: &str| -> Vec<String> {
        s.split_whitespace()
            .map(|w| w.trim_matches('.').to_lowercase())
            .filter(|w| w.len() > 1)
            .collect()
    };
    let (a, b) = (words(a), words(b));
    match (a.first(), a.last(), b.first(), b.last()) {
        (Some(af), Some(al), Some(bf), Some(bl)) => {
            af == bf && (al == bl || a.len() == 1 || b.len() == 1)
        }
        _ => false,
    }
}

/// "2026-01-31|5123456" -> (day, cents).
fn parse_anchor(s: &str) -> Option<(fin_core::NaiveDate, i64)> {
    let (d, c) = s.split_once('|')?;
    Some((crate::parse_day(d).ok()?, c.parse().ok()?))
}

fn random_id() -> String {
    let mut b = [0u8; 8];
    getrandom::getrandom(&mut b).expect("system randomness");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl App {
    /// The Golden account a statement's account is: same institution and last four, else the
    /// only investment account whose name has those digits.
    fn find_statement_account(
        &self,
        institution: &str,
        last4: &str,
    ) -> Result<Option<i64>, String> {
        let ids = self.db.account_identities().map_err(|e| e.to_string())?;
        let short = short_institution(institution).to_lowercase();
        let by_number: Vec<i64> = ids
            .iter()
            .filter(|(_, inst, l4)| {
                l4.as_deref() == Some(last4)
                    && (short.is_empty()
                        || inst
                            .as_deref()
                            .is_none_or(|i| i.is_empty() || i.to_lowercase().contains(&short)))
            })
            .map(|(id, _, _)| id.0)
            .collect();
        if let [only] = by_number.as_slice() {
            return Ok(Some(*only));
        }
        let accounts = self.accounts()?;
        let named: Vec<i64> = accounts
            .iter()
            .filter(|a| crate::is_investment_kind(&a.kind) && a.name.contains(last4))
            .map(|a| a.id)
            .collect();
        Ok(match named.as_slice() {
            [only] => Some(*only),
            _ => None,
        })
    }

    /// Bring everything an investment statement says into Golden. See the module notes.
    pub fn import_investment_statement(
        &mut self,
        st: &InvestmentStatement,
    ) -> Result<StatementChanges, String> {
        self.require_edit()?;
        // A name the person corrected before for one of these accounts wins over what was read.
        let institution = self
            .corrected_company(st.accounts.iter().map(|a| a.last4.as_str()))
            .unwrap_or_else(|| st.institution.clone());
        let short = short_institution(&institution);
        let saved_household = self.household_is_saved()?;
        let household = if saved_household {
            Some(self.household()?)
        } else {
            None
        };
        let mut undo = UndoRecord::default();
        let mut changes = StatementChanges {
            id: random_id(),
            institution: institution.clone(),
            period_end: st.period_end.map(|d| d.format("%Y-%m-%d").to_string()),
            ..Default::default()
        };
        let mut holdings = self.holdings()?;
        let mut holdings_changed = false;
        let mut mirrors: std::collections::BTreeMap<(String, String), Vec<fin_ingest::ParsedTxn>> =
            Default::default();
        // What each of those accounts is, when a line says (a 529, a Roth IRA, savings).
        // The statement's own lines behind each, to mark as transfers: (account, day, cents, payee).
        type Origin = (i64, fin_core::NaiveDate, i64, String);
        let mut origins: std::collections::BTreeMap<(String, String), Vec<Origin>> =
            Default::default();
        let mut hints: std::collections::BTreeMap<(String, String), (&'static str, &'static str)> =
            Default::default();
        let mut lenders: std::collections::BTreeMap<String, Vec<(String, i64)>> =
            Default::default();
        // Cards and other debts paid at a bank: (surely a card, payments, the lines paying it).
        #[allow(clippy::type_complexity)]
        let mut cards: std::collections::BTreeMap<
            (String, String),
            (
                bool,
                Vec<(String, i64)>,
                Vec<(i64, fin_core::NaiveDate, i64, String)>,
            ),
        > = Default::default();
        for a in &st.accounts {
            let (id, created) = match self.find_statement_account(&institution, &a.last4)? {
                Some(id) => (id, false),
                None => {
                    let base = if short.is_empty() {
                        "Investment".to_string()
                    } else {
                        short.clone()
                    };
                    let mut name = format!("{base} {} {}", a.kind.label(), a.last4);
                    let taken = self.accounts()?;
                    let mut n = 2;
                    while taken.iter().any(|t| t.name.eq_ignore_ascii_case(&name)) {
                        name = format!("{base} {} {} ({n})", a.kind.label(), a.last4);
                        n += 1;
                    }
                    let id = self
                        .db
                        .add_account(
                            &name,
                            db_kind(a.kind),
                            (!institution.is_empty()).then_some(institution.as_str()),
                            Some(&a.last4),
                        )
                        .map_err(|e| e.to_string())?;
                    undo.created_accounts.push(id.0);
                    (id.0, true)
                }
            };
            self.db
                .fill_account_identity(
                    AccountId(id),
                    (!institution.is_empty()).then_some(institution.as_str()),
                    Some(&a.last4),
                )
                .map_err(|e| e.to_string())?;
            let name = self
                .accounts()?
                .into_iter()
                .find(|x| x.id == id)
                .map(|x| x.name)
                .unwrap_or_default();
            let owner = self.statement_owner(id, a, created, household.as_ref())?;
            let mut change = AccountChange {
                account_id: id,
                name: name.clone(),
                kind: a.kind.label().to_string(),
                last4: a.last4.clone(),
                created,
                owner,
                value_cents: None,
                value_day: None,
                holdings: 0,
                read: a.activity.len(),
                added: 0,
                duplicates: 0,
                problem: None,
            };
            // Activity: the statement import, with its duplicate checks and Plaid hand-over.
            if !a.activity.is_empty() {
                let before = self.db.max_txn_id().map_err(|e| e.to_string())?;
                let kind = self
                    .accounts()?
                    .into_iter()
                    .find(|x| x.id == id)
                    .map(|x| x.kind)
                    .unwrap_or_else(|| db_kind(a.kind).to_string());
                match self.import_rows(a.activity.clone(), None, None, &name, &kind) {
                    Ok(r) => {
                        change.added = r.added;
                        change.duplicates = r.skipped_duplicates;
                        undo.added_txns.extend(
                            self.db
                                .txn_ids_after(AccountId(id), before)
                                .map_err(|e| e.to_string())?,
                        );
                    }
                    Err(e) => change.problem = Some(e),
                }
            }
            // The other side of a transfer to another bank (Wells Fargo, Bank of America): that
            // account, with the money logged as arriving or leaving there.
            for t in &a.activity {
                // A payment to a mortgage or other loan: that debt, made when Golden lacks it.
                if t.amount.cents() < 0 {
                    let paid = (t.day.format("%Y-%m-%d").to_string(), -t.amount.cents());
                    if let Some(l) = fin_ingest::billers::loan_payee(&t.payee) {
                        lenders.entry(l.name.to_string()).or_default().push(paid);
                        continue;
                    }
                    // A card payment (Bank of America ******5108): that card, as a debt.
                    if let Some((card, last4, surely)) = fin_ingest::billers::card_payee(&t.payee) {
                        if !short_institution(card.name).eq_ignore_ascii_case(&short) {
                            let e = cards
                                .entry((card.name.to_string(), last4.unwrap_or_default()))
                                .or_default();
                            e.0 |= surely;
                            e.1.push(paid);
                            e.2.push((id, t.day, t.amount.cents(), t.payee.clone()));
                            continue;
                        }
                    }
                }
                let Some((bank, last4)) = fin_ingest::billers::counterparty(&t.payee) else {
                    continue;
                };
                if short_institution(bank.name).eq_ignore_ascii_case(&short) {
                    continue;
                }
                let toward = if t.amount.cents() < 0 { "from" } else { "to" };
                let hint = fin_ingest::billers::account_kind_hint(&t.payee);
                // With no account number, the kind tells two accounts at one bank apart
                // ("Vanguard 529" and a Vanguard brokerage account).
                let key = (
                    bank.name.to_string(),
                    last4.unwrap_or_else(|| hint.map(|h| h.1.to_string()).unwrap_or_default()),
                );
                if let Some(h) = hint {
                    hints.entry(key.clone()).or_insert(h);
                }
                origins.entry(key.clone()).or_default().push((
                    id,
                    t.day,
                    t.amount.cents(),
                    t.payee.clone(),
                ));
                mirrors.entry(key).or_default().push(fin_ingest::ParsedTxn {
                    day: t.day,
                    amount: fin_core::Money::from_cents(-t.amount.cents()),
                    payee: format!("Transfer {toward} {name}"),
                    memo: String::new(),
                });
            }
            // Value and holdings: only from the newest statement for the account. The value is
            // kept as an anchor ("day|cents"), so lines added later for days up to it (an older
            // statement, a late bank line) don't move the value the statement printed.
            let day_key = format!("{DAY_PREFIX}{id}");
            let last = self.db.get_setting(&day_key).map_err(|e| e.to_string())?;
            let anchor = last.as_deref().and_then(parse_anchor);
            let end = st.period_end;
            let newest = match (end, anchor) {
                (Some(e), Some((l, _))) => e >= l,
                _ => true,
            };
            let value = if newest {
                a.ending.map(|v| (end, v.cents()))
            } else {
                anchor.map(|(d, c)| (Some(d), c))
            };
            if let Some((day, cents)) = value {
                let through = self
                    .db
                    .account_sum_through(
                        AccountId(id),
                        day.unwrap_or(fin_core::NaiveDate::from_ymd_opt(9999, 12, 31).unwrap()),
                    )
                    .map_err(|e| e.to_string())?;
                let before = self
                    .db
                    .opening_of(AccountId(id))
                    .map_err(|e| e.to_string())?;
                undo.openings.push((id, before));
                self.db
                    .set_opening(AccountId(id), cents - through)
                    .map_err(|e| e.to_string())?;
                if newest {
                    change.value_cents = Some(cents);
                    change.value_day = changes.period_end.clone();
                    if let Some(e) = &changes.period_end {
                        undo.days.push((id, last.clone()));
                        self.db
                            .set_setting(&day_key, &format!("{e}|{cents}"))
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
            if newest && !a.holdings.is_empty() {
                if !holdings_changed {
                    undo.holdings = Some(holdings.clone());
                }
                holdings_changed = true;
                holdings.retain(|h| h.account_id != Some(id));
                for h in &a.holdings {
                    holdings.push(Holding {
                        name: match &h.symbol {
                            Some(s) => format!("{} ({s})", h.name),
                            None => h.name.clone(),
                        },
                        value_cents: h.value.cents(),
                        class: class_of(h.kind),
                        expense_bp: 0,
                        single_stock: h.single_stock,
                        ticker: h.symbol.clone(),
                        shares: h.quantity,
                        price_cents: h.price_cents,
                        price_day: changes.period_end.clone(),
                        account_id: Some(id),
                    });
                }
                change.holdings = a.holdings.len();
            }
            changes.accounts.push(change);
        }
        for (lender, paid) in lenders {
            if let Some(change) =
                self.debt_account(&lender, "", "loan", "loan", &short, &paid, &mut undo)?
            {
                changes.accounts.push(change);
            }
        }
        for ((issuer, last4), (surely, paid, lines)) in cards {
            // Paying a card moves money to it: the purchases are the spending, once its
            // statement comes in. So the payment is a transfer, not spending.
            let (kind, label) = if surely {
                ("credit", "card")
            } else {
                ("credit", "card or loan")
            };
            if let Some(change) =
                self.debt_account(&issuer, &last4, kind, label, &short, &paid, &mut undo)?
            {
                changes.accounts.push(change);
            }
            self.mark_lines_transfer(&lines)?;
        }
        for ((bank, last4), lines) in mirrors {
            let hint = hints.get(&(bank.clone(), last4.clone())).copied();
            let from_lines = origins
                .remove(&(bank.clone(), last4.clone()))
                .unwrap_or_default();
            // A kind standing in for a missing number is a name, not the last four.
            let last4 = if last4.chars().all(|c| c.is_ascii_digit()) && last4.len() == 4 {
                last4
            } else {
                String::new()
            };
            if let Some(change) =
                self.transfer_account(&bank, &last4, hint, &short, lines, &from_lines, &mut undo)?
            {
                changes.accounts.push(change);
            }
        }
        if holdings_changed {
            // A statement's holdings can pass the hand-entered limit; keep the newest 200.
            let keep = holdings.len().saturating_sub(200);
            holdings.drain(..keep);
            self.save_holdings(&holdings)?;
        }
        changes.people = self.statement_people(st, household.as_ref());
        self.db
            .set_setting(
                &format!("{PREFIX}{}", changes.id),
                &serde_json::to_string(&undo).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        Ok(changes)
    }

    /// The account at another bank that a statement's transfers went to or came from: found by
    /// bank and last four, or made and marked as needing a statement. The transfers are logged
    /// on it (the duplicate checks keep a second statement from logging them twice).
    #[allow(clippy::too_many_arguments)]
    fn transfer_account(
        &mut self,
        bank: &str,
        last4: &str,
        hint: Option<(&'static str, &'static str)>,
        from: &str,
        lines: Vec<fin_ingest::ParsedTxn>,
        from_lines: &[(i64, fin_core::NaiveDate, i64, String)],
        undo: &mut UndoRecord,
    ) -> Result<Option<AccountChange>, String> {
        let ids = self.db.account_identities().map_err(|e| e.to_string())?;
        let accounts = self.accounts()?;
        let (kind, label) = hint.unwrap_or(("checking", ""));
        let wanted = if !last4.is_empty() {
            format!("{bank} {last4}")
        } else if !label.is_empty() {
            format!("{bank} {label}")
        } else {
            format!("{bank} account")
        };
        let found = ids.iter().find(|(id, inst, l4)| {
            inst.as_deref()
                .is_some_and(|i| i.eq_ignore_ascii_case(bank))
                && if last4.is_empty() {
                    // No number: the account of that bank made under the same name.
                    l4.as_deref().unwrap_or("").is_empty()
                        && accounts
                            .iter()
                            .any(|a| a.id == id.0 && a.name.eq_ignore_ascii_case(&wanted))
                } else {
                    l4.as_deref().unwrap_or("") == last4
                }
        });
        let (id, created) = match found {
            Some((id, _, _)) => (id.0, false),
            None => {
                let mut name = wanted.clone();
                let taken = self.accounts()?;
                let mut n = 2;
                let base = name.clone();
                while taken.iter().any(|t| t.name.eq_ignore_ascii_case(&name)) {
                    name = format!("{base} ({n})");
                    n += 1;
                }
                let id = self
                    .db
                    .add_account(
                        &name,
                        kind,
                        Some(bank),
                        (!last4.is_empty()).then_some(last4),
                    )
                    .map_err(|e| e.to_string())?;
                undo.created_accounts.push(id.0);
                let from = if from.is_empty() {
                    "an investment"
                } else {
                    from
                };
                self.db
                    .set_setting(
                        &format!("{NEEDS_INFO_PREFIX}{}", id.0),
                        &format!("Made from transfers on your {from} statement. Add a {bank} statement or its balance."),
                    )
                    .map_err(|e| e.to_string())?;
                (id.0, true)
            }
        };
        let acct = self
            .accounts()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or("That account is gone.")?;
        let read = lines.len();
        let before = self.db.max_txn_id().map_err(|e| e.to_string())?;
        let mut change = AccountChange {
            account_id: id,
            name: acct.name.clone(),
            kind: if label.is_empty() {
                "Bank account (from transfers)".into()
            } else {
                format!("{label} (from transfers)")
            },
            last4: last4.to_string(),
            created,
            owner: None,
            value_cents: None,
            value_day: None,
            holdings: 0,
            read,
            added: 0,
            duplicates: 0,
            problem: None,
        };
        match self.import_rows(lines, None, None, &acct.name, &acct.kind) {
            Ok(r) => {
                change.added = r.added;
                change.duplicates = r.skipped_duplicates;
                undo.added_txns.extend(
                    self.db
                        .txn_ids_after(AccountId(id), before)
                        .map_err(|e| e.to_string())?,
                );
            }
            Err(e) => change.problem = Some(e),
        }
        // Both sides are a transfer, whatever the lines were filed under before (a deposit from
        // a 529 is not pay).
        let cat = Some(crate::transfers::CATEGORY);
        let far = fin_core::NaiveDate::from_ymd_opt(9999, 12, 31).unwrap();
        for (acct_id, day, cents, payee) in from_lines {
            for t in self
                .db
                .txns_between(*day, *day)
                .map_err(|e| e.to_string())?
            {
                let ours =
                    t.account.0 == *acct_id && t.amount.cents() == *cents && &t.payee == payee;
                let theirs = t.account.0 == id && t.amount.cents() == -*cents;
                if (ours || theirs) && t.category.as_deref() != cat {
                    self.db
                        .set_txn_category(t.id, cat)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        // Golden doesn't know what this account holds, only what moved: money that left it
        // shouldn't make it read as owing (a 529 isn't a debt), so it starts at no less than zero.
        let flagged = self
            .db
            .get_setting(&format!("{NEEDS_INFO_PREFIX}{id}"))
            .map_err(|e| e.to_string())?
            .is_some();
        if flagged {
            let sum = self
                .db
                .account_sum_through(AccountId(id), far)
                .map_err(|e| e.to_string())?;
            let open = self
                .db
                .opening_of(AccountId(id))
                .map_err(|e| e.to_string())?;
            if open + sum < 0 {
                undo.openings.push((id, open));
                self.db
                    .set_opening(AccountId(id), -sum)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(Some(change))
    }

    /// A debt the statement shows payments to (a mortgage at Carrington, a Bank of America
    /// card): found by lender (and card number), or made with no balance yet and marked as
    /// needing its statement. Payments stay where they are (spending on the mortgage or card);
    /// the debt is added and the payments seen are kept with it, so Loans can show how much is
    /// paid and how often while the balance is unknown.
    #[allow(clippy::too_many_arguments)]
    fn debt_account(
        &mut self,
        lender: &str,
        last4: &str,
        kind: &str,
        label: &str,
        from: &str,
        paid: &[(String, i64)],
        undo: &mut UndoRecord,
    ) -> Result<Option<AccountChange>, String> {
        let ids = self.db.account_identities().map_err(|e| e.to_string())?;
        let accounts = self.accounts()?;
        let found = ids.iter().find(|(id, inst, l4)| {
            inst.as_deref()
                .is_some_and(|i| i.eq_ignore_ascii_case(lender))
                && (last4.is_empty() || l4.as_deref().is_none_or(|l| l.is_empty() || l == last4))
                && accounts
                    .iter()
                    .any(|a| a.id == id.0 && matches!(a.kind.as_str(), "loan" | "credit"))
        });
        if let Some((id, _, _)) = found {
            self.add_payments_seen(id.0, paid)?;
            return Ok(None);
        }
        let base = if last4.is_empty() {
            format!("{lender} {label}")
        } else {
            format!("{lender} {label} {last4}")
        };
        let mut name = base.clone();
        let mut n = 2;
        while accounts.iter().any(|t| t.name.eq_ignore_ascii_case(&name)) {
            name = format!("{base} ({n})");
            n += 1;
        }
        let id = self
            .db
            .add_account(
                &name,
                kind,
                Some(lender),
                (!last4.is_empty()).then_some(last4),
            )
            .map_err(|e| e.to_string())?;
        undo.created_accounts.push(id.0);
        let from = if from.is_empty() {
            "an investment"
        } else {
            from
        };
        self.db
            .set_setting(
                &format!("{NEEDS_INFO_PREFIX}{}", id.0),
                &format!("Payments to {lender} show on your {from} statement. Add a {lender} statement to see what you owe."),
            )
            .map_err(|e| e.to_string())?;
        self.add_payments_seen(id.0, paid)?;
        Ok(Some(AccountChange {
            account_id: id.0,
            name,
            kind: format!("{} (from payments)", capitalise(label)),
            last4: last4.to_string(),
            created: true,
            owner: None,
            value_cents: None,
            value_day: None,
            holdings: 0,
            read: 0,
            added: 0,
            duplicates: 0,
            problem: None,
        }))
    }

    /// Mark a statement's own lines as transfers: (account, day, cents, payee).
    fn mark_lines_transfer(
        &mut self,
        lines: &[(i64, fin_core::NaiveDate, i64, String)],
    ) -> Result<(), String> {
        let cat = Some(crate::transfers::CATEGORY);
        for (acct, day, cents, payee) in lines {
            for t in self
                .db
                .txns_between(*day, *day)
                .map_err(|e| e.to_string())?
            {
                if t.account.0 == *acct
                    && t.amount.cents() == *cents
                    && &t.payee == payee
                    && t.category.as_deref() != cat
                {
                    self.db
                        .set_txn_category(t.id, cat)
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }

    /// Keep payments seen toward a debt with no statement yet ("day|cents" pairs), without
    /// repeats when a statement is read again.
    fn add_payments_seen(&mut self, id: i64, paid: &[(String, i64)]) -> Result<(), String> {
        let key = format!("{PAYMENTS_PREFIX}{id}");
        let mut seen: Vec<(String, i64)> = self
            .db
            .get_setting(&key)
            .map_err(|e| e.to_string())?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        for p in paid {
            if !seen.contains(p) {
                seen.push(p.clone());
            }
        }
        seen.sort();
        self.db
            .set_setting(
                &key,
                &serde_json::to_string(&seen).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }

    /// Set the owner of a new account from its registration: one household person, or joint.
    fn statement_owner(
        &self,
        id: i64,
        a: &InvestmentAccount,
        created: bool,
        household: Option<&crate::household::Household>,
    ) -> Result<Option<String>, String> {
        let Some(h) = household else { return Ok(None) };
        let matched: Vec<&crate::household::PersonRow> = a
            .owners
            .iter()
            .filter_map(|o| h.people.iter().find(|p| same_name(&p.name, o)))
            .collect();
        let (owner, label) = match (a.kind, matched.as_slice()) {
            (AccountType::Joint, _) => ("joint".to_string(), "Joint".to_string()),
            (_, [p]) if a.owners.len() == 1 => (p.id.clone(), p.name.clone()),
            _ => return Ok(None),
        };
        if created {
            self.set_account_owner(id, &owner)?;
        }
        Ok(Some(label))
    }

    /// People a statement names who aren't in the household yet.
    fn statement_people(
        &self,
        st: &InvestmentStatement,
        household: Option<&crate::household::Household>,
    ) -> Vec<PersonSuggestion> {
        let known = |n: &str| {
            household.is_some_and(|h| {
                h.people.iter().any(|p| same_name(&p.name, n))
                    || h.children.iter().any(|c| same_name(&c.name, n))
            })
        };
        let mut out: Vec<PersonSuggestion> = vec![];
        let short = short_institution(&st.institution);
        for a in &st.accounts {
            let label = format!("{} {} {}", short, a.kind.label(), a.last4)
                .trim()
                .to_string();
            let joint = a.owners.len() > 1;
            let named = a
                .owners
                .iter()
                .map(|n| (n, if joint { "joint owner" } else { "owner" }))
                .chain(a.beneficiaries.iter().map(|n| (n, "beneficiary")))
                .chain(a.minor.iter().map(|n| (n, "child")));
            for (n, role) in named {
                if known(n) {
                    continue;
                }
                match out.iter_mut().find(|p| same_name(&p.name, n)) {
                    Some(p) => {
                        if !p.accounts.contains(&label) {
                            p.accounts.push(label.clone());
                        }
                    }
                    None => out.push(PersonSuggestion {
                        name: n.clone(),
                        role: role.to_string(),
                        accounts: vec![label.clone()],
                    }),
                }
            }
        }
        out
    }

    /// Undo everything one statement import did: the lines it added go, the accounts it made
    /// go (with anything since added to them), and values and holdings go back to what they
    /// were. Returns false when there is nothing to undo (done already, or unknown).
    pub fn undo_statement_import(&mut self, id: &str) -> Result<bool, String> {
        self.require_edit()?;
        let key = format!("{PREFIX}{id}");
        let Some(raw) = self.db.get_setting(&key).map_err(|e| e.to_string())? else {
            return Ok(false);
        };
        let undo: UndoRecord = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        // Nothing in a closed month changes, here as anywhere.
        for id in &undo.added_txns {
            if let Ok(t) = self.db.get_txn(*id) {
                self.ensure_open(t.day)?;
            }
        }
        self.db
            .remove_txns(&undo.added_txns)
            .map_err(|e| e.to_string())?;
        for (acct, cents) in &undo.openings {
            let _ = self.db.set_opening(AccountId(*acct), *cents);
        }
        for (acct, day) in &undo.days {
            let k = format!("{DAY_PREFIX}{acct}");
            match day {
                Some(d) => self.db.set_setting(&k, d),
                None => self.db.delete_setting(&k),
            }
            .map_err(|e| e.to_string())?;
        }
        if let Some(h) = &undo.holdings {
            self.save_holdings(h)?;
        }
        for acct in &undo.created_accounts {
            self.db
                .delete_account_and_lines(AccountId(*acct))
                .map_err(|e| e.to_string())?;
        }
        self.db.delete_setting(&key).map_err(|e| e.to_string())?;
        self.mark_statement_undone(id);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn institution_names_shorten() {
        assert_eq!(short_institution("Fidelity Investments"), "Fidelity");
        assert_eq!(short_institution("Charles Schwab"), "Charles Schwab");
        assert_eq!(short_institution("Vanguard"), "Vanguard");
    }

    #[test]
    fn names_match_on_first_and_last() {
        assert!(same_name("Alex Sample", "Alex Q Sample"));
        assert!(same_name("alex sample", "ALEX SAMPLE"));
        assert!(!same_name("Alex Sample", "Jordan Sample"));
        assert!(same_name("Alex", "Alex Sample"));
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
