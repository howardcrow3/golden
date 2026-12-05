//! Mine, yours and ours. Each account belongs to one person in the household or is joint; a
//! line can be given its own owner, and a split part its own. Owners are labels only: every
//! line still counts once, so the owners' shares always add up to the whole household.
use crate::App;
use fin_db::ledger::AccountId;
use fin_db::owners::Owner;
use serde::Serialize;
use std::collections::HashMap;

/// One owner a person can pick: a household member, or "joint".
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OwnerChoice {
    /// A person id, or "joint".
    pub id: String,
    pub label: String,
}

/// Everything needed to say who owns a line or split part, read once.
pub struct Owners {
    accounts: HashMap<i64, Owner>,
    lines: HashMap<i64, Owner>,
    parts: HashMap<i64, Vec<Option<Owner>>>,
    known: Vec<String>,
}

impl Owners {
    fn known(&self, o: Owner) -> Owner {
        match o {
            Owner::Person(ref id) if !self.known.contains(id) => Owner::Joint,
            o => o,
        }
    }

    /// A line's owner: its own, else its account's. Someone no longer in the household counts
    /// as joint.
    pub fn line(&self, txn_id: i64, account_id: i64) -> Owner {
        let o = self
            .lines
            .get(&txn_id)
            .or_else(|| self.accounts.get(&account_id))
            .cloned()
            .unwrap_or(Owner::Joint);
        self.known(o)
    }

    /// The owner of split part `index` of a line: its own, else the line's.
    pub fn part(&self, txn_id: i64, account_id: i64, index: usize) -> Owner {
        match self
            .parts
            .get(&txn_id)
            .and_then(|p| p.get(index))
            .cloned()
            .flatten()
        {
            Some(o) => self.known(o),
            None => self.line(txn_id, account_id),
        }
    }

    pub fn account(&self, account_id: i64) -> Owner {
        self.known(
            self.accounts
                .get(&account_id)
                .cloned()
                .unwrap_or(Owner::Joint),
        )
    }
}

impl App {
    /// The household's people, then "Joint".
    pub fn owner_choices(&self) -> Result<Vec<OwnerChoice>, String> {
        let h = self.household()?;
        let mut out: Vec<OwnerChoice> = h
            .people
            .iter()
            .enumerate()
            .map(|(i, p)| OwnerChoice {
                id: p.id.clone(),
                label: if p.name.trim().is_empty() {
                    format!("Person {}", i + 1)
                } else {
                    p.name.trim().to_string()
                },
            })
            .collect();
        out.push(OwnerChoice {
            id: "joint".into(),
            label: "Joint".into(),
        });
        Ok(out)
    }

    /// The label for an owner ("Joint" or the person's name).
    pub fn owner_label(choices: &[OwnerChoice], o: &Owner) -> String {
        choices
            .iter()
            .find(|c| c.id == o.as_str())
            .map(|c| c.label.clone())
            .unwrap_or_else(|| "Joint".into())
    }

    /// "joint" or the id of someone in the household.
    fn owner_from(&self, id: &str) -> Result<Owner, String> {
        let o = Owner::parse(id).map_err(|_| "Pick someone in the household, or Joint.")?;
        if let Owner::Person(p) = &o {
            if !self.household()?.people.iter().any(|x| &x.id == p) {
                return Err("That person isn't in the household.".into());
            }
        }
        Ok(o)
    }

    /// Say whose account this is ("joint" or a person id).
    pub fn set_account_owner(&self, account_id: i64, owner: &str) -> Result<(), String> {
        self.require_edit()?;
        let o = self.owner_from(owner)?;
        let own = self.db.txn_owners().map_err(|e| e.to_string())?;
        self.ensure_account_open(account_id, |id| own.contains_key(&id))?;
        self.db
            .set_account_owner(AccountId(account_id), &o)
            .map_err(|_| "No such account.".to_string())
    }

    /// Give one transaction its own owner, or `None` to follow its account again.
    pub fn set_txn_owner(&self, id: i64, owner: Option<&str>) -> Result<(), String> {
        self.require_edit()?;
        let o = owner.map(|s| self.owner_from(s)).transpose()?;
        self.ensure_line_open(id)?;
        self.db
            .set_txn_owner(id, o.as_ref())
            .map_err(|_| "No such transaction.".to_string())
    }

    /// Give each part of a split transaction its own owner (`None` follows the transaction).
    pub fn set_split_owners(&self, id: i64, owners: &[Option<String>]) -> Result<(), String> {
        self.require_edit()?;
        let list = owners
            .iter()
            .map(|o| o.as_deref().map(|s| self.owner_from(s)).transpose())
            .collect::<Result<Vec<_>, _>>()?;
        self.ensure_line_open(id)?;
        self.db
            .set_split_owners(id, &list)
            .map_err(|e| e.to_string())
    }

    /// Read every owner once, for reports and exports.
    pub fn owners(&self) -> Result<Owners, String> {
        Ok(Owners {
            accounts: self.db.account_owners().map_err(|e| e.to_string())?,
            lines: self.db.txn_owners().map_err(|e| e.to_string())?,
            parts: self.db.split_owners().map_err(|e| e.to_string())?,
            known: self.household()?.people.into_iter().map(|p| p.id).collect(),
        })
    }
}
