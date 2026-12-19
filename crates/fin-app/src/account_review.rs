//! All accounts: one place to check what Golden found. Every account with its institution,
//! type, last four, owner, balance and the statement it comes from, what each account needs,
//! and the statements that brought in nothing, so the person can check them and fix them.
//!
//! Which statement an account comes from is read from the documents themselves (their text is
//! kept with them), so it also covers documents added before this screen existed.
use crate::statement_data::NEEDS_INFO_PREFIX;
use crate::App;
use fin_ingest::docclass::{classify, Kind};
use serde::Serialize;
use std::collections::HashMap;

/// The statement an account's figures come from.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceDoc {
    pub document_id: i64,
    pub name: String,
    /// The day the statement is for (YYYY-MM-DD).
    pub day: Option<String>,
    /// The value it printed for this account, when it prints one.
    pub value_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAccount {
    pub id: i64,
    pub name: String,
    /// The account's kind in Golden ("checking", "retirement"...).
    pub kind: String,
    /// How the statement describes it ("Roth IRA"), when one does.
    pub kind_label: Option<String>,
    pub institution: Option<String>,
    pub last4: Option<String>,
    /// "Joint" or the person's name.
    pub owner: String,
    pub balance_cents: i64,
    /// The day the balance is as of: the newest statement's, else the newest line's.
    pub as_of: Option<String>,
    /// The newest statement for the account.
    pub source: Option<SourceDoc>,
    /// How many statements Golden holds for it.
    pub statements: usize,
    /// What the account needs, in plain words, when something is missing or looks wrong.
    pub needs: Option<String>,
    /// For a debt Golden knows only from payments: how much is paid and how often.
    pub payments: Option<crate::statement_data::PaymentsSeen>,
}

/// A statement that brought in nothing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnreadDoc {
    pub document_id: i64,
    pub name: String,
    pub added: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountsReview {
    pub accounts: Vec<ReviewAccount>,
    pub unread: Vec<UnreadDoc>,
    pub assets_cents: i64,
    pub debts_cents: i64,
    /// Statements that name accounts Golden doesn't have (Read statements again brings them in).
    pub missing_accounts: usize,
}

/// What Read statements again did.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RereadReport {
    pub statements: usize,
    pub accounts_created: usize,
    pub values_set: usize,
    pub lines_added: usize,
}

/// One account a document shows.
struct Seen {
    institution: String,
    last4: String,
    kind_label: Option<String>,
    day: Option<chrono::NaiveDate>,
    value_cents: Option<i64>,
}

/// The accounts a statement's text shows: an investment statement's accounts, or a bank or
/// card statement's one account.
fn seen_in(text: &str) -> Option<Vec<Seen>> {
    let kind = classify(text);
    if kind == Kind::BrokerageStatement {
        if let Some(st) = fin_ingest::brokerage::parse(text) {
            return Some(
                st.accounts
                    .iter()
                    .map(|a| Seen {
                        institution: st.institution.clone(),
                        last4: a.last4.clone(),
                        kind_label: Some(a.kind.label().to_string()),
                        day: st.period_end,
                        value_cents: a.ending.map(|m| m.cents()),
                    })
                    .collect(),
            );
        }
        return Some(vec![]);
    }
    if matches!(kind, Kind::BankStatement | Kind::CreditCardStatement) {
        let b = fin_ingest::bill::parse_bill(text);
        let closing = fin_ingest::pdf::closing_balance(text);
        return Some(match b.last4 {
            Some(l) => vec![Seen {
                institution: b.biller.clone(),
                last4: l,
                kind_label: None,
                day: closing.map(|c| c.0).or(b.statement_date),
                value_cents: closing.map(|c| c.1.cents()),
            }],
            None => vec![],
        });
    }
    None
}

/// "fidelity investments" and "Fidelity" are the same institution.
fn same_institution(a: &str, b: &str) -> bool {
    let s = |x: &str| crate::statement_data::short_institution(x).to_lowercase();
    a.is_empty() || b.is_empty() || s(a) == s(b)
}

impl App {
    /// Everything for the All accounts screen.
    pub fn accounts_review(&self) -> Result<AccountsReview, String> {
        let accounts = self.accounts()?;
        let ids: HashMap<i64, (Option<String>, Option<String>)> = self
            .db
            .account_identities()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, i, l)| (id.0, (i, l)))
            .collect();
        let choices = self.owner_choices()?;
        let owners = self.owners()?;
        // Which documents show which account.
        let mut sources: HashMap<i64, (SourceDoc, usize, Option<String>)> = HashMap::new();
        let mut unread: Vec<UnreadDoc> = vec![];
        let mut missing = 0;
        let docs = self.db.list_documents("").map_err(|e| e.to_string())?;
        for d in &docs {
            let text = self
                .db
                .document_text(d.id)
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            let statement_name = d.name.to_lowercase().contains("statement");
            if text.trim().is_empty() {
                if statement_name {
                    unread.push(UnreadDoc {
                        document_id: d.id,
                        name: d.name.clone(),
                        added: d.added.clone(),
                        reason: "No text could be read from it. Open it and check it, or add the bank's download instead.".into(),
                    });
                }
                continue;
            }
            let Some(seen) = seen_in(&text) else {
                if statement_name {
                    unread.push(UnreadDoc {
                        document_id: d.id,
                        name: d.name.clone(),
                        added: d.added.clone(),
                        reason: "It doesn't read as a statement: probably a summary, notices or a page of terms. Nothing to bring in.".into(),
                    });
                }
                continue;
            };
            if seen.is_empty() {
                unread.push(UnreadDoc {
                    document_id: d.id,
                    name: d.name.clone(),
                    added: d.added.clone(),
                    reason: "It reads as a statement, but no account number or ending value was found on it. It may be a summary page; open it to check.".into(),
                });
                continue;
            }
            let mut matched_any = false;
            for s in &seen {
                let hit = accounts.iter().find(|a| {
                    ids.get(&a.id).is_some_and(|(inst, l4)| {
                        l4.as_deref() == Some(s.last4.as_str())
                            && same_institution(inst.as_deref().unwrap_or(""), &s.institution)
                    })
                });
                let Some(a) = hit else { continue };
                matched_any = true;
                let doc = SourceDoc {
                    document_id: d.id,
                    name: d.name.clone(),
                    day: s.day.map(|x| x.format("%Y-%m-%d").to_string()),
                    value_cents: s.value_cents,
                };
                let e = sources
                    .entry(a.id)
                    .or_insert_with(|| (doc.clone(), 0, s.kind_label.clone()));
                e.1 += 1;
                if doc.day > e.0.day {
                    e.0 = doc;
                    e.2 = s.kind_label.clone().or(e.2.clone());
                }
            }
            if !matched_any {
                missing += 1;
                let names: Vec<String> = seen.iter().map(|s| format!("…{}", s.last4)).collect();
                unread.push(UnreadDoc {
                    document_id: d.id,
                    name: d.name.clone(),
                    added: d.added.clone(),
                    reason: format!(
                        "It shows account {} that isn't in Golden yet. Read statements again to bring it in.",
                        names.join(", ")
                    ),
                });
            }
        }
        let mut out = vec![];
        let (mut assets, mut debts) = (0i64, 0i64);
        for a in accounts {
            let (institution, last4) = ids.get(&a.id).cloned().unwrap_or_default();
            let src = sources.remove(&a.id);
            let flagged = self
                .db
                .get_setting(&format!("{NEEDS_INFO_PREFIX}{}", a.id))
                .map_err(|e| e.to_string())?;
            let payments = self
                .db
                .get_setting(&format!(
                    "{}{}",
                    crate::statement_data::PAYMENTS_PREFIX,
                    a.id
                ))
                .map_err(|e| e.to_string())?
                .and_then(|v| serde_json::from_str::<Vec<(String, i64)>>(&v).ok())
                .and_then(|v| crate::statement_data::payments_seen(&v));
            let investment = crate::is_investment_kind(&a.kind);
            let owed = matches!(a.kind.as_str(), "credit" | "loan");
            let needs = if let Some(f) = flagged.filter(|_| src.is_none()) {
                Some(f)
            } else if investment && a.balance_cents < 0 {
                Some("Shows below zero, so its statement value wasn't read. Use Read statements again, or set its balance.".into())
            } else if let Some((s, _, _)) = src.as_ref().filter(|(s, _, _)| {
                s.value_cents
                    .is_some_and(|v| (v - a.balance_cents).abs() > 100 && !owed)
            }) {
                Some(format!(
                    "The newest statement says {}, but Golden shows {}. Read statements again, or check the lines added since.",
                    fin_core::Money::from_cents(s.value_cents.unwrap_or(0)),
                    fin_core::Money::from_cents(a.balance_cents)
                ))
            } else if src.is_none() && investment {
                Some("No statement for this account yet. Add one, or set its balance.".into())
            } else {
                None
            };
            let as_of = src.as_ref().and_then(|s| s.0.day.clone()).or(self
                .db
                .last_day_of(fin_db::ledger::AccountId(a.id))
                .map_err(|e| e.to_string())?);
            if a.balance_cents >= 0 && !owed {
                assets += a.balance_cents;
            } else {
                debts += a.balance_cents.abs();
            }
            out.push(ReviewAccount {
                owner: App::owner_label(&choices, &owners.account(a.id)),
                id: a.id,
                name: a.name,
                kind: a.kind,
                kind_label: src.as_ref().and_then(|s| s.2.clone()),
                institution: institution.filter(|s| !s.is_empty()),
                last4: last4.filter(|s| !s.is_empty()),
                balance_cents: a.balance_cents,
                as_of,
                statements: src.as_ref().map(|s| s.1).unwrap_or(0),
                source: src.map(|s| s.0),
                needs,
                payments,
            });
        }
        Ok(AccountsReview {
            accounts: out,
            unread,
            assets_cents: assets,
            debts_cents: debts,
            missing_accounts: missing,
        })
    }

    /// Read every investment statement Golden holds again, oldest first, and bring in what it
    /// shows: accounts it missed, values, holdings and activity. The usual duplicate checks keep
    /// anything already in from coming in twice, and the newest statement sets each value.
    pub fn reread_statements(&mut self) -> Result<RereadReport, String> {
        self.require_edit()?;
        let docs = self.db.list_documents("").map_err(|e| e.to_string())?;
        let mut statements = vec![];
        for d in docs {
            let text = self
                .db
                .document_text(d.id)
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            if classify(&text) != Kind::BrokerageStatement {
                continue;
            }
            if let Some(st) = fin_ingest::brokerage::parse(&text) {
                statements.push(st);
            }
        }
        statements.sort_by_key(|s| s.period_end);
        let mut r = RereadReport::default();
        for st in statements {
            let c = self.import_investment_statement(&st)?;
            r.statements += 1;
            r.accounts_created += c.accounts.iter().filter(|a| a.created).count();
            r.values_set += c
                .accounts
                .iter()
                .filter(|a| a.value_cents.is_some())
                .count();
            r.lines_added += c.accounts.iter().map(|a| a.added).sum::<usize>();
        }
        Ok(r)
    }
}
