//! Fixing a document Golden filed wrongly, and remembering the fix.
//!
//! "Fix details" on a filed document takes the company, account number and statement date the
//! person enters and files it again under them: renamed and moved in the Golden folder, the
//! vault copy renamed, and the accounts an investment statement made renamed to match. Nothing
//! is imported twice. A corrected company is remembered for the account number, so the next
//! statement for that account is filed and brought in under the right name from the start
//! (Settings > Documents lists these and can forget one).
use crate::filing_log::FilingEntry;
use crate::inbox::{Refiling, Whole};
use crate::App;
use fin_db::ledger::AccountId;
use serde::{Deserialize, Serialize};

const KEY: &str = "statement_corrections";
/// Corrections kept; the oldest go first.
const MAX: usize = 200;

/// "Statements for the account ending 2300 are Fidelity's."
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Correction {
    pub last4: String,
    pub company: String,
}

/// What the person entered on "Fix details". Empty means "keep what was read".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocFix {
    #[serde(default)]
    pub company: Option<String>,
    /// The account's last four digits.
    #[serde(default)]
    pub last4: Option<String>,
    /// The statement date, YYYY-MM-DD.
    #[serde(default)]
    pub date: Option<String>,
}

fn some_text(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// The account number at the end of a filed name ("2026 January 31 Chase Checking 4821
/// statement.pdf" is 4821). The year at the front doesn't count.
pub(crate) fn last4_in_name(name: &str) -> Option<String> {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.split_whitespace()
        .skip(1)
        .filter(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()))
        .last()
        .map(str::to_string)
}

impl App {
    /// Every company correction, newest last.
    pub fn statement_corrections(&self) -> Vec<Correction> {
        self.db
            .get_setting(KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    fn save_corrections(&self, list: &[Correction]) -> Result<(), String> {
        let j = serde_json::to_string(list).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &j).map_err(|e| e.to_string())
    }

    /// Forget the correction for an account number. False when there was none.
    pub fn forget_statement_correction(&self, last4: &str) -> Result<bool, String> {
        self.require_edit()?;
        let mut list = self.statement_corrections();
        let before = list.len();
        list.retain(|c| c.last4 != last4.trim());
        if list.len() == before {
            return Ok(false);
        }
        self.save_corrections(&list)?;
        Ok(true)
    }

    fn learn_company(&self, last4: &str, company: &str) -> Result<(), String> {
        let mut list = self.statement_corrections();
        list.retain(|c| c.last4 != last4);
        list.push(Correction {
            last4: last4.to_string(),
            company: company.to_string(),
        });
        if list.len() > MAX {
            list.drain(..list.len() - MAX);
        }
        self.save_corrections(&list)
    }

    /// The company the person said statements for one of these account numbers are from.
    pub(crate) fn corrected_company<'a>(
        &self,
        last4s: impl IntoIterator<Item = &'a str>,
    ) -> Option<String> {
        let list = self.statement_corrections();
        if list.is_empty() {
            return None;
        }
        last4s.into_iter().find_map(|l| {
            list.iter()
                .rev()
                .find(|c| c.last4 == l)
                .map(|c| c.company.clone())
        })
    }

    /// File a document again with the person's corrections (see the module notes). `filed_as`
    /// is where it is filed now, as the Recent filing list shows it. Returns the updated entry.
    pub fn fix_filed_document(
        &mut self,
        filed_as: &str,
        fix: &DocFix,
    ) -> Result<FilingEntry, String> {
        self.require_edit()?;
        let company = some_text(&fix.company)
            .map(|c| fin_ingest::bill::tidy_name(&c))
            .filter(|c| !c.is_empty());
        if company.as_ref().is_some_and(|c| c.chars().count() > 60) {
            return Err("Enter the company's name (up to 60 letters).".into());
        }
        let last4 = some_text(&fix.last4);
        if let Some(l) = &last4 {
            if l.len() != 4 || !l.chars().all(|c| c.is_ascii_digit()) {
                return Err("Enter the account's last four digits.".into());
            }
        }
        let date = match some_text(&fix.date) {
            Some(d) => Some(
                crate::parse_day(&d)
                    .map_err(|_| "Enter the statement date as YYYY-MM-DD.".to_string())?,
            ),
            None => None,
        };
        if company.is_none() && last4.is_none() && date.is_none() {
            return Err("Enter what to change.".into());
        }
        let entry = self
            .filing_log()?
            .into_iter()
            .find(|e| e.filed_as.as_deref() == Some(filed_as))
            .ok_or("That document isn't in Recent filing any more.")?;
        let path = self.filed_file(filed_as)?;
        let bytes = std::fs::read(&path).map_err(|e| format!("Could not read that file: {e}"))?;

        // Accounts the statement made take the corrected company's name. Accounts it matched
        // were already in Golden under the person's own names, so they stay as they are.
        let mut changes = entry.changes.clone().filter(|c| !c.undone);
        let mut renamed: Vec<(i64, String)> = vec![];
        if let (Some(name), Some(c)) = (&company, changes.as_mut()) {
            let short = crate::statement_data::short_institution(name);
            for a in c.accounts.iter_mut().filter(|a| a.created) {
                let new = format!("{} {} {}", short, a.kind, a.last4)
                    .trim()
                    .to_string();
                if new != a.name {
                    self.db
                        .rename_account_at(AccountId(a.account_id), &new, name)
                        .map_err(|e| e.to_string())?;
                    renamed.push((a.account_id, new.clone()));
                    a.name = new;
                }
            }
            c.institution = name.clone();
        }
        // Remember the company for the account numbers this document is about.
        if let Some(name) = &company {
            let numbers: Vec<String> = match (&last4, &changes) {
                (Some(l), _) => vec![l.clone()],
                (None, Some(c)) => c.accounts.iter().map(|a| a.last4.clone()).collect(),
                (None, None) => last4_in_name(&entry.name).into_iter().collect(),
            };
            for n in numbers {
                self.learn_company(&n, name)?;
            }
        }

        // File it again: the old vault copy goes, the new one takes the corrected name.
        if let Some(id) = self
            .db
            .find_document_by_content(&bytes)
            .map_err(|e| e.to_string())?
        {
            self.db.delete_document(id).map_err(|e| e.to_string())?;
        }
        let whole = Whole::refiling(
            Refiling {
                company: company.clone(),
                last4: last4.clone(),
                date,
                changes: changes.clone(),
            },
            entry.pages.clone(),
            entry.split_from.is_some(),
        );
        let filed = self
            .file_document_if(&entry.original, &bytes, false, &whole)?
            .ok_or("That document couldn't be filed again.")?;
        if filed.filed_as.as_deref() != Some(filed_as) {
            // The old copy, now filed under its new name.
            let _ = std::fs::remove_file(&path);
        }

        let mut updated = entry.clone();
        updated.name = filed.name.clone();
        updated.filed_as = filed.filed_as.clone();
        updated.path = filed
            .filed_as
            .as_deref()
            .and_then(|r| self.filed_file(r).ok())
            .map(|p| p.to_string_lossy().to_string());
        updated.changes = changes.or(entry.changes.clone());
        updated.note = Some(match &company {
            Some(c) => format!(
                "Fixed by you. Golden will file this account's statements as {c} from now on."
            ),
            None => "Fixed by you.".to_string(),
        });
        let new_entry = updated.clone();
        let changes_id = entry.changes.as_ref().map(|c| c.id.clone());
        self.edit_filing_log(|list| {
            for e in list.iter_mut() {
                if e.filed_as.as_deref() == Some(filed_as) {
                    *e = new_entry.clone();
                    continue;
                }
                // Other parts of the same statement show the accounts' new names too.
                if let (Some(id), Some(c)) = (&changes_id, e.changes.as_mut()) {
                    if &c.id == id {
                        for a in c.accounts.iter_mut() {
                            if let Some((_, n)) = renamed.iter().find(|(i, _)| *i == a.account_id) {
                                a.name = n.clone();
                            }
                        }
                        if let Some(name) = &company {
                            c.institution = name.clone();
                        }
                    }
                }
            }
        })?;
        Ok(updated)
    }
}
