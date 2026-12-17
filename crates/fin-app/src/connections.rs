//! The Connections page (SC-2): every outside service Golden can talk to, what it is sent, and
//! whether it is in use right now. Golden is private by default: with nothing here in use, none
//! of your data leaves the computer (only the anonymous usage statistics, which hold none).
use crate::App;
use serde::Serialize;

/// The always-on anonymous usage statistics (see `fin_license::usage`).
const USAGE: &str = "Anonymous usage statistics";
/// Checking for new versions of Golden. Sends none of your data, so it does not end Private mode.
const UPDATES: &str = "Update check";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub name: String,
    /// Where it connects ("this computer" when it never leaves).
    pub host: String,
    /// What is sent, in plain words.
    pub sends: String,
    /// True when you have turned it on or are using it now.
    pub in_use: bool,
    /// Always runs, or only when you ask?
    pub when: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Connections {
    /// True when nothing on the list is in use, so no financial data leaves this computer.
    pub private: bool,
    pub items: Vec<Connection>,
}

impl App {
    pub fn connections(&self) -> Result<Connections, String> {
        let saved = self.model_settings()?;
        let local_model = !saved.endpoint.trim().is_empty();
        let banks_on = self.bank_items()?.iter().any(|i| i.status == "active");
        let ai = self.ai_settings()?;
        let cloud_on = ai.mode == "cloud" && ai.consented;
        let updates_on = self
            .db
            .get_setting(crate::updates::AUTO_CHECK_KEY)
            .map_err(|e| e.to_string())?
            .as_deref()
            != Some("off");
        let backup_cloud = self.backups_to_cloud()?;
        let assistants_on = self.assistant_access_on()?;
        let notice_on = self.recap_notice()?.on;
        let household = self.sync_household_status()?;
        let logos_on = self.company_logos_on()?;
        let items = vec![
            Connection {
                name: "Household sync".into(),
                host: household
                    .folder
                    .clone()
                    .unwrap_or_else(|| "A folder a cloud service syncs".into()),
                sends: "What you share with your partner's Golden: shared accounts and their transactions, Balance only accounts' balances, shared settings, budgets and plans. Sealed with a key only your two computers hold, so the cloud service can't read them. Private accounts never go.".into(),
                in_use: household.folder.is_some(),
                when: "Off until you start or join a household in Settings, Household. Then every few minutes while Golden is open".into(),
            },
            Connection {
                name: "Backups in cloud storage".into(),
                host: backup_cloud.unwrap_or("A folder a cloud service syncs").into(),
                sends: "Scheduled backups of your database, encrypted with the key in this computer's keychain, so the service stores them but can't read them. Backups go to a folder on this computer unless you choose one that a cloud service syncs.".into(),
                in_use: backup_cloud.is_some(),
                when: "Only if you choose a synced folder in Settings, Backups. Then on your backup schedule".into(),
            },
            Connection {
                name: "Built-in model download".into(),
                host: "huggingface.co".into(),
                sends: "A request for the model file, which shows your internet address. None of your financial data.".into(),
                in_use: false,
                when: "Only when you press Download".into(),
            },
            Connection {
                name: "Model on this computer".into(),
                host: "this computer".into(),
                sends: "Questions and scrubbed text to a model you run yourself. It never leaves this computer.".into(),
                in_use: local_model,
                when: "Only if you set a local model address".into(),
            },
            Connection {
                name: "Turtle AI cloud".into(),
                host: "ai.turtlebox.studio, on Amazon Web Services in the US".into(),
                sends: "Only what an AI feature you set to Cloud needs: your question, merchant names, amounts and dates, or category totals, plus your licence key to sign in. Names, email addresses and phone numbers are replaced first unless you turn that off. Never account or routing numbers, bank sign-ins or files. Nothing is kept after the reply.".into(),
                in_use: cloud_on,
                when: "Off until you choose Turtle AI cloud in Settings, AI. Then only when you use a feature set to Cloud".into(),
            },
            Connection {
                name: "AI assistants (MCP)".into(),
                host: "An assistant app you set up, such as Claude Desktop, and that app's AI service".into(),
                sends: "Whatever an assistant you connected asks Golden for: balances, transactions, budgets, plan results and tax estimates. Golden answers only on this computer, but a cloud assistant sends what it reads to its own service. Golden can't see or limit what happens after that. Every request is listed in Settings, Assistants.".into(),
                in_use: assistants_on,
                when: "Off until you turn it on in Settings, Assistants. Then whenever a connected assistant asks".into(),
            },
            Connection {
                name: "Company logos".into(),
                host: "Each company's own website, such as chase.com or netflix.com".into(),
                sends: "A request for the company's home page and icon, only for companies in your accounts, bills and transactions. It shows your internet address to that company's site. None of your financial data. The pictures are kept on this computer.".into(),
                in_use: logos_on,
                when: "Off until you turn on Company logos here. Then once for each company that shows up, and again after 30 days if its site had none".into(),
            },
            Connection {
                name: "Buy or manage your licence".into(),
                host: "turtlebox.studio".into(),
                sends: "Nothing from Golden. Your browser opens the store page.".into(),
                in_use: false,
                when: "Only when you press Buy".into(),
            },
            Connection {
                name: USAGE.into(),
                host: "feedback.turtlebox.studio".into(),
                sends: "Which features were used, opened or left unfinished, with Golden's version, operating system, licence type and install week. No name, email, licence key or identifier, and none of your financial data, amounts, names, files or text. Part of the terms and cannot be turned off.".into(),
                in_use: true,
                when: "Once a day, in every mode including Private mode, after you accept the terms".into(),
            },
            Connection {
                name: UPDATES.into(),
                host: "updates.turtlebox.studio".into(),
                sends: "A request for the list of the newest Golden version, which shows your internet address, Golden's version and your operating system. None of your financial data. Updates are checked against Golden's signature before anything is installed.".into(),
                in_use: updates_on,
                when: "When Golden opens, every hour while it is open, and when you come back to it, in every mode including Private mode. Turn it off in About; you can still check by hand".into(),
            },
            Connection {
                name: "Send feedback".into(),
                host: "feedback.turtlebox.studio".into(),
                sends: "Only what you write in the feedback form: your star rating, your words, and your email if you add it, with Golden's version and your operating system. None of your financial data.".into(),
                in_use: false,
                when: "Only when you press Send".into(),
            },
            Connection {
                name: "Monday recap email".into(),
                host: "feedback.turtlebox.studio, then Amazon's email service".into(),
                sends: "Your email address, and once a week a request to email you that your recap is ready. The email has no figures; your recap stays on this computer.".into(),
                in_use: notice_on,
                when: "Off until you turn on Email me on Mondays in the recap. Then once a week".into(),
            },
            Connection {
                name: "Bank connections (Plaid)".into(),
                host: "Golden's bank sync service, then plaid.com".into(),
                sends: "Your licence key and a bank sign-in token go to Golden's sync service, which asks Plaid for your transactions and passes them back to this computer. Once per bank, the service also asks Plaid for the bank's name, logo and colour, for the account list. Plaid sees your bank sign-in; Golden never does. Needs the Plaid add-on.".into(),
                in_use: banks_on,
                when: "Off until you connect a bank. Then about once a day, or when you press Sync".into(),
            },
        ];
        // A local-address model never leaves the computer, so only services that do count here.
        // Private mode is about your data: the anonymous usage statistics and the update check (no financial
        // data in either) do not end it.
        let private = !items
            .iter()
            .any(|c| c.in_use && c.host != "this computer" && c.name != USAGE && c.name != UPDATES);
        Ok(Connections { private, items })
    }
}

/// The word the person must type to erase everything.
pub const ERASE_WORD: &str = "DELETE";

impl App {
    /// SC-1: delete every account, transaction, household member, budget, rule and saved
    /// setting in one step. The trial start and licence are kept so erasing can't reset the trial.
    /// Statement files already filed in the library folder are not touched.
    pub fn erase_all_data(&mut self, confirm: &str) -> Result<(), String> {
        if confirm.trim() != ERASE_WORD {
            return Err(format!("Type {ERASE_WORD} to confirm."));
        }
        // Erasing the settings would forget a linked bank while its access token stays in the
        // keychain and the Plaid connection stays live, so those must be unlinked first.
        if !self.bank_items()?.is_empty() {
            return Err(
                "Unlink your banks on the Banks page first, so their sign-ins are removed too. Then erase."
                    .into(),
            );
        }
        // Leave the household first, so erasing here doesn't erase your partner's copy too.
        self.sync_leave_household()?;
        self.db
            .erase_personal_data(crate::licensing::KEEP_ON_ERASE)
            .map_err(|e| e.to_string())?;
        self.rules = crate::RuleSet::starter();
        self.library_root = self.library_default.clone();
        self.refresh_interpreter();
        Ok(())
    }
}
