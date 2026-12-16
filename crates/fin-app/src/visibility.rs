//! What a partner's copy of Golden receives with household sync: each account is Shared,
//! Balance only or Private, and a single line can be kept private inside a shared account.
//! None of this changes any total on this computer.
use crate::App;
use fin_db::ledger::AccountId;
use fin_db::visibility::Visibility;

impl App {
    pub fn set_account_visibility(&self, account_id: i64, visibility: &str) -> Result<(), String> {
        self.require_edit()?;
        let v = Visibility::parse(visibility)
            .map_err(|_| "Choose Shared, Balance only or Private.".to_string())?;
        let gid = self
            .db
            .gid_of("account", account_id)
            .map_err(|e| e.to_string())?
            .ok_or("No such account.")?;
        if self
            .db
            .sync_from_partner("account", &gid)
            .map_err(|e| e.to_string())?
        {
            return Err(
                "This account comes from your partner's Golden, so they choose what it shares."
                    .into(),
            );
        }
        self.db
            .set_account_visibility(AccountId(account_id), v)
            .map_err(|_| "No such account.".to_string())
    }

    /// Keep one line's payee, memo, note and category from a partner; its amount still syncs
    /// so balances and totals agree on both computers.
    pub fn set_txn_private(&self, txn_id: i64, private: bool) -> Result<(), String> {
        self.require_edit()?;
        self.db
            .set_txn_private(txn_id, private)
            .map_err(|_| "No such transaction.".to_string())
    }
}
