//! What leaves this computer for the partner's copy. Shared accounts send everything; a private
//! line in a shared account sends its date, amount and account but not who, what or why; a
//! Balance only account sends itself with its balance and none of its lines; a Private account
//! sends nothing. Changing an account's level takes back (or sends) what the partner holds. An
//! account made from the partner's changes is theirs to set, so its level is not sent or taken.
use crate::App;
use fin_db::outbox::{Change, ACCOUNT_FIELDS, DOCUMENT_FIELDS, TXN_FIELDS};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Shown for a private line's payee on the partner's copy.
pub const PRIVATE_PAYEE: &str = "Private";

/// Fields of a private line the partner never sees, with what it sees instead.
pub fn masked(field: &str) -> Option<Value> {
    Some(match field {
        "payee" => json!(PRIVATE_PAYEE),
        "memo" | "note" | "tags" => json!(""),
        "category" | "merchant" | "stream" | "external_id" => Value::Null,
        "splits" => json!([]),
        _ => return None,
    })
}

/// One change to send, before it is stamped.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Planned {
    Set(String, String, String, Value),
    Delete(String, String),
}

const SHARED_AS: &str = "sync.shared_as";

struct Acct {
    id: i64,
    vis: String,
    balance: i64,
}

impl App {
    fn shared_as(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(self
            .db
            .get_setting(SHARED_AS)
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// The level an account is sent at: what its owner chose here, or always "shared" for an
    /// account that came from the partner (they decide what it shares).
    fn send_level(&self, gid: &str, vis: &str) -> Result<String, String> {
        if self
            .db
            .sync_from_partner("account", gid)
            .map_err(|e| e.to_string())?
        {
            return Ok("shared".into());
        }
        Ok(vis.to_string())
    }

    /// Fields that differ from what the partner holds; everything when the row was taken back
    /// earlier (so the new values beat the removal).
    fn plan_row(
        &self,
        table: &str,
        gid: &str,
        want: Map<String, Value>,
        out: &mut Vec<Planned>,
    ) -> Result<(), String> {
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        let known = db.sync_field_values(table, gid).map_err(e)?;
        let all = db.sync_tomb(table, gid).map_err(e)?.is_some() || known.is_empty();
        for (f, v) in want {
            if all || known.get(&f) != Some(&v) {
                out.push(Planned::Set(table.into(), gid.into(), f, v));
            }
        }
        Ok(())
    }

    /// Take a row back from the partner's copy, if the partner was ever told about it.
    fn plan_take_back(&self, table: &str, gid: &str, out: &mut Vec<Planned>) -> Result<(), String> {
        let e = |e: fin_db::DbError| e.to_string();
        if !self.db.sync_field_values(table, gid).map_err(e)?.is_empty() {
            out.push(Planned::Delete(table.into(), gid.into()));
            self.db.forget_sync_fields(table, gid).map_err(e)?;
        }
        Ok(())
    }

    fn txn_wanted(&self, id: i64, private: bool) -> Result<Option<Map<String, Value>>, String> {
        let Some(mut v) = self
            .db
            .sync_values("txn", id, &TXN_FIELDS)
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        if private {
            for (k, x) in v.iter_mut() {
                if let Some(m) = masked(k) {
                    *x = m;
                }
            }
        }
        Ok(Some(v))
    }

    fn plan_account(
        &self,
        gid: &str,
        a: &Acct,
        level: &str,
        out: &mut Vec<Planned>,
    ) -> Result<(), String> {
        let Some(mut want) = self
            .db
            .sync_values("account", a.id, &ACCOUNT_FIELDS)
            .map_err(|e| e.to_string())?
        else {
            return Ok(());
        };
        want.remove("visibility");
        if level == "balance" {
            want.insert("opening_cents".into(), json!(a.balance));
        }
        self.plan_row("account", gid, want, out)
    }

    /// Turn the noted changes into what may be sent.
    pub(crate) fn sync_plan(&self, changes: &[Change]) -> Result<Vec<Planned>, String> {
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        let mut out = Vec::new();
        let mut shared_as = self.shared_as()?;
        let accts: BTreeMap<String, Acct> = {
            let ids: BTreeMap<i64, String> = db
                .account_visibilities()
                .map_err(e)?
                .into_iter()
                .map(|(id, v)| (id, v.as_str().to_string()))
                .collect();
            let mut m = BTreeMap::new();
            for a in self.accounts()? {
                if let Some(g) = db.gid_of("account", a.id).map_err(e)? {
                    m.insert(
                        g,
                        Acct {
                            id: a.id,
                            vis: ids.get(&a.id).cloned().unwrap_or_else(|| "shared".into()),
                            balance: a.balance_cents,
                        },
                    );
                }
            }
            m
        };
        let level_by_id: BTreeMap<i64, (String, String)> = {
            let mut m = BTreeMap::new();
            for (g, a) in &accts {
                m.insert(a.id, (g.clone(), self.send_level(g, &a.vis)?));
            }
            m
        };
        let mut balance_refresh: BTreeSet<String> = BTreeSet::new();
        let mut done_accounts: BTreeSet<String> = BTreeSet::new();

        for c in changes.iter().filter(|c| c.table == "account") {
            done_accounts.insert(c.gid.clone());
            if c.delete {
                self.plan_take_back("account", &c.gid, &mut out)?;
                shared_as.remove(&c.gid);
                continue;
            }
            let Some(a) = accts.get(&c.gid) else { continue };
            let level = self.send_level(&c.gid, &a.vis)?;
            let before = shared_as.get(&c.gid).cloned();
            match level.as_str() {
                "private" => {
                    for (_, g) in db.sync_account_documents(a.id).map_err(e)? {
                        self.plan_take_back("document", &g, &mut out)?;
                    }
                    for (_, g) in db.sync_account_txns(a.id).map_err(e)? {
                        self.plan_take_back("txn", &g, &mut out)?;
                    }
                    self.plan_take_back("account", &c.gid, &mut out)?;
                    shared_as.insert(c.gid.clone(), "private".into());
                }
                "balance" => {
                    if before.as_deref() != Some("balance") {
                        for (_, g) in db.sync_account_documents(a.id).map_err(e)? {
                            self.plan_take_back("document", &g, &mut out)?;
                        }
                        for (_, g) in db.sync_account_txns(a.id).map_err(e)? {
                            self.plan_take_back("txn", &g, &mut out)?;
                        }
                    }
                    self.plan_account(&c.gid, a, "balance", &mut out)?;
                    shared_as.insert(c.gid.clone(), "balance".into());
                }
                _ => {
                    self.plan_account(&c.gid, a, "shared", &mut out)?;
                    if before.is_some() && before.as_deref() != Some("shared") {
                        // Coming back from Balance only or Private: send every line again.
                        for (id, g) in db.sync_account_txns(a.id).map_err(e)? {
                            let private = db.sync_txn_place(&g).map_err(e)?.is_some_and(|p| p.2);
                            if let Some(w) = self.txn_wanted(id, private)? {
                                self.plan_row("txn", &g, w, &mut out)?;
                            }
                        }
                    }
                    shared_as.insert(c.gid.clone(), "shared".into());
                }
            }
        }

        for c in changes.iter().filter(|c| c.table == "txn") {
            if c.delete {
                self.plan_take_back("txn", &c.gid, &mut out)?;
                continue;
            }
            let Some((id, account, private)) = db.sync_txn_place(&c.gid).map_err(e)? else {
                continue;
            };
            let Some((agid, level)) = level_by_id.get(&account) else {
                continue;
            };
            match level.as_str() {
                "shared" => {
                    if !shared_as.contains_key(agid) && !done_accounts.contains(agid) {
                        // A line in an account the partner hasn't heard of yet (sync turned on
                        // after the account was made): send the account first.
                        let a = &accts[agid];
                        self.plan_account(agid, a, "shared", &mut out)?;
                        shared_as.insert(agid.clone(), "shared".into());
                        done_accounts.insert(agid.clone());
                    }
                    if let Some(w) = self.txn_wanted(id, private)? {
                        self.plan_row("txn", &c.gid, w, &mut out)?;
                    }
                }
                "balance" => {
                    // A line moved here from a shared account is taken back.
                    self.plan_take_back("txn", &c.gid, &mut out)?;
                    balance_refresh.insert(agid.clone());
                }
                _ => self.plan_take_back("txn", &c.gid, &mut out)?,
            }
        }

        for g in balance_refresh {
            if !done_accounts.contains(&g) {
                if let Some(a) = accts.get(&g) {
                    self.plan_account(&g, a, "balance", &mut out)?;
                    shared_as.insert(g.clone(), "balance".into());
                }
            }
        }

        for c in changes.iter().filter(|c| c.table == "document") {
            if c.delete {
                self.plan_take_back("document", &c.gid, &mut out)?;
                continue;
            }
            let Some(id) = db.id_of_gid("document", &c.gid).map_err(e)? else {
                continue;
            };
            let Some(want) = db
                .sync_values("document", id, &DOCUMENT_FIELDS)
                .map_err(e)?
            else {
                continue;
            };
            // A receipt shows what a line was for: it goes only with a fully shared line.
            let ok = match want.get("txn").and_then(|v| v.as_str()) {
                None => true,
                Some(tg) => match db.sync_txn_place(tg).map_err(e)? {
                    Some((_, account, private)) => {
                        !private
                            && level_by_id
                                .get(&account)
                                .is_some_and(|(_, l)| l == "shared")
                    }
                    None => false,
                },
            };
            if ok {
                self.plan_row("document", &c.gid, want, &mut out)?;
            } else {
                self.plan_take_back("document", &c.gid, &mut out)?;
            }
        }

        db.set_setting(
            SHARED_AS,
            &serde_json::to_string(&shared_as).map_err(|e| e.to_string())?,
        )
        .map_err(e)?;
        Ok(out)
    }

    /// Whether a partner's change may touch this row here: rows in accounts kept from the
    /// partner are never changed by them, and a private line's hidden fields stay as they are.
    pub(crate) fn sync_may_write(
        &self,
        table: &str,
        gid: &str,
        field: Option<&str>,
    ) -> Result<bool, String> {
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        if field == Some("visibility") {
            return Ok(false);
        }
        let account_open = |account: i64| -> Result<bool, String> {
            let vis = db.account_visibilities().map_err(e)?;
            Ok(vis.get(&account).is_none_or(|v| v.as_str() == "shared"))
        };
        match table {
            "account" => match db.id_of_gid("account", gid).map_err(e)? {
                Some(id) => account_open(id),
                None => Ok(true),
            },
            "txn" => match db.sync_txn_place(gid).map_err(e)? {
                Some((_, account, private)) => Ok(account_open(account)?
                    && !(private && field.is_some_and(|f| masked(f).is_some()))),
                None => Ok(true),
            },
            _ => Ok(true),
        }
    }
}
