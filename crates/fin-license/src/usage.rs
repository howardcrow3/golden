//! Anonymous usage statistics (the High Turtle usage service, `POST https://feedback.turtlebox.studio/v1/usage`;
//! spec in the highturtle repo, feedback/USAGE.md).
//!
//! Golden counts which features are opened, used and abandoned (by the commands the screens run), keeps those
//! counts in a small file on this computer, and at most once a day sends one summary. The summary has no install
//! id, license key, email, name, account, amount, file name or any financial data: only the app version, OS,
//! license type, feature ids from [`CATALOG`], whole numbers and a few fixed setting values. It is part of the
//! terms the person accepts (terms version [`TERMS_VERSION`] or later) and nothing is sent before that.
//!
//! Everything here is pure (no network, no files) so it can be tested; the app shell does the I/O.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The first terms version that includes these statistics. Nothing is sent until the person has accepted this
/// version or a later one.
pub const TERMS_VERSION: &str = "2026-12-05";

pub const USAGE_URL: &str = "https://feedback.turtlebox.studio/v1/usage";

/// Our own computers (the High Turtle team's) send no usage statistics, so they don't show up as installs on the
/// funnel dashboard. A computer is ours when the file `.turtlebox-internal` exists in the user's home folder
/// (macOS/Linux: `touch ~/.turtlebox-internal`; Windows PowerShell: `New-Item $HOME\.turtlebox-internal`).
/// The same marker works for Backer, CeeVee and Golden.
pub const INTERNAL_MARKER: &str = ".turtlebox-internal";

/// True on a computer marked as ours (see [`INTERNAL_MARKER`]).
pub fn our_machine() -> bool {
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()));
    home.map(|h| our_machine_in(std::path::Path::new(&h)))
        .unwrap_or(false)
}

/// [`our_machine`] for a given home folder.
pub fn our_machine_in(home: &std::path::Path) -> bool {
    home.join(INTERNAL_MARKER).exists()
}

/// Every feature id Golden reports. A pull request that adds a feature adds its id here, and to
/// [`command_feature`], in the same change. Ids are never reused for something else.
pub const CATALOG: &[&str] = &[
    "golden.transactions.view",
    "golden.transactions.categorize",
    "golden.transactions.split",
    "golden.transactions.notes",
    "golden.accounts.view",
    "golden.accounts.edit",
    "golden.import.statement",
    "golden.import.watch_folder",
    "golden.import.paystub",
    "golden.import.ssa",
    "golden.export.transactions",
    "golden.export.workbook",
    "golden.export.plan_file",
    "golden.backup.export",
    "golden.backup.restore",
    "golden.report.save",
    "golden.budgets.view",
    "golden.budgets.set",
    "golden.cash_flow.view",
    "golden.recurring.view",
    "golden.recurring.cancel_mark",
    "golden.forecast.view",
    "golden.balance_sheet.view",
    "golden.net_worth.view",
    "golden.goals.view",
    "golden.goals.set",
    "golden.journal.add",
    "golden.insights.view",
    "golden.month.close",
    "golden.debts.view",
    "golden.debts.edit",
    "golden.household.view",
    "golden.household.edit",
    "golden.plan.view",
    "golden.plan.run",
    "golden.plan.make",
    "golden.plan.quick",
    "golden.plan.assumptions",
    "golden.scenarios.view",
    "golden.scenarios.edit",
    "golden.scenarios.compare",
    "golden.tools.whatif",
    "golden.tools.retire_when",
    "golden.tools.safe_spend",
    "golden.tools.roth",
    "golden.tools.sepp",
    "golden.tools.social_security",
    "golden.tools.backtest",
    "golden.tools.rent_vs_buy",
    "golden.tools.daf",
    "golden.tools.mortgage",
    "golden.tools.care_cost",
    "golden.tools.withholding",
    "golden.tools.rsu",
    "golden.tools.espp",
    "golden.tax.estimate",
    "golden.tax.prior_year",
    "golden.investments.view",
    "golden.investments.edit",
    "golden.investments.checkup",
    "golden.investments.allocate",
    "golden.investments.harvest",
    "golden.watch_lists.view",
    "golden.watch_lists.edit",
    "golden.vault.view",
    "golden.vault.add",
    "golden.vault.match",
    "golden.business.enable",
    "golden.business.schedule_c",
    "golden.business.quarterly",
    "golden.business.estimated_payments",
    "golden.chat.ask",
    "golden.ai.settings",
    "golden.ai.suggest",
    "golden.model.download",
    "golden.bank.connect",
    "golden.bank.sync",
    "golden.bank.unlink",
    "golden.bank.pause",
    "golden.license.activate",
    "golden.license.buy",
    "golden.feedback.send",
    "golden.data.erase",
    "golden.help.log",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Its screen or panel was shown.
    Opened,
    /// Its main action completed.
    Used,
    /// Started but cancelled or failed.
    Abandoned,
}

impl Signal {
    pub fn parse(s: &str) -> Option<Signal> {
        match s {
            "opened" => Some(Signal::Opened),
            "used" => Some(Signal::Used),
            "abandoned" => Some(Signal::Abandoned),
            _ => None,
        }
    }
}

/// The feature a screen command stands for. Commands the screens run on their own to fill in or refresh what is
/// shown (status, progress, lists for pickers) are not counted, so the numbers reflect what people do.
pub fn command_feature(command: &str) -> Option<(&'static str, Signal)> {
    use Signal::*;
    Some(match command {
        "transactions" | "all_transactions" => ("golden.transactions.view", Opened),
        "set_category" | "set_txn_side" | "set_txn_owner" => {
            ("golden.transactions.categorize", Used)
        }
        "set_splits" | "set_split_owners" => ("golden.transactions.split", Used),
        "set_note_tags" => ("golden.transactions.notes", Used),
        "accounts" => ("golden.accounts.view", Opened),
        "set_account_side"
        | "set_account_owner"
        | "set_opening_balance"
        | "set_amounts_reversed" => ("golden.accounts.edit", Used),
        "import_statement" | "import_file" | "import_folder" => ("golden.import.statement", Used),
        "watch_folder" | "add_watched_folder" => ("golden.import.watch_folder", Used),
        "stop_watching" | "remove_watched_folder" => ("golden.import.watch_folder", Abandoned),
        "read_paystub" => ("golden.import.paystub", Opened),
        "apply_paystub" => ("golden.import.paystub", Used),
        "read_ssa_statement" => ("golden.import.ssa", Opened),
        "apply_ssa_statement" => ("golden.import.ssa", Used),
        "export_transactions" | "export_transactions_xlsx" => ("golden.export.transactions", Used),
        "export_household_workbook" => ("golden.export.workbook", Used),
        "export_plan_file" | "import_plan_file" => ("golden.export.plan_file", Used),
        "export_backup" => ("golden.backup.export", Used),
        "restore_backup" => ("golden.backup.restore", Used),
        "save_report" => ("golden.report.save", Used),
        "budget_status" => ("golden.budgets.view", Opened),
        "set_budget" | "set_budget_rollover" => ("golden.budgets.set", Used),
        "cash_flow" => ("golden.cash_flow.view", Opened),
        "recurring" => ("golden.recurring.view", Opened),
        "set_cancel_mark" => ("golden.recurring.cancel_mark", Used),
        "forecast" => ("golden.forecast.view", Opened),
        "balance_sheet" => ("golden.balance_sheet.view", Opened),
        "net_worth_history" => ("golden.net_worth.view", Opened),
        "goals" | "progress" => ("golden.goals.view", Opened),
        "set_goal" | "remove_goal" => ("golden.goals.set", Used),
        "add_journal_entry" => ("golden.journal.add", Used),
        "insights" => ("golden.insights.view", Opened),
        "close_month" => ("golden.month.close", Used),
        "reopen_month" => ("golden.month.close", Abandoned),
        "debt_plan" => ("golden.debts.view", Opened),
        "set_debt_terms" | "add_debt" => ("golden.debts.edit", Used),
        "household" => ("golden.household.view", Opened),
        "save_household" | "set_pick" => ("golden.household.edit", Used),
        "assumptions" => ("golden.plan.view", Opened),
        "run_plan" => ("golden.plan.run", Used),
        "make_plan" => ("golden.plan.make", Used),
        "undo_make_plan" => ("golden.plan.make", Abandoned),
        "quick_plan" => ("golden.plan.quick", Used),
        "suggest_assumptions" => ("golden.plan.assumptions", Used),
        "list_scenarios" => ("golden.scenarios.view", Opened),
        "save_scenario" | "delete_scenario" | "rename_scenario" | "duplicate_scenario"
        | "move_scenario" => ("golden.scenarios.edit", Used),
        "compare_scenarios" => ("golden.scenarios.compare", Used),
        "whatif" | "keep_whatif" => ("golden.tools.whatif", Used),
        "retire_when" => ("golden.tools.retire_when", Used),
        "safe_spend" => ("golden.tools.safe_spend", Used),
        "roth_explore" => ("golden.tools.roth", Used),
        "sepp" => ("golden.tools.sepp", Used),
        "ss_explore" => ("golden.tools.social_security", Used),
        "backtest" | "backtest_compare" | "bootstrap" => ("golden.tools.backtest", Used),
        "rent_vs_buy" => ("golden.tools.rent_vs_buy", Used),
        "daf_bunching" => ("golden.tools.daf", Used),
        "mortgage_offset" => ("golden.tools.mortgage", Used),
        "care_cost" => ("golden.tools.care_cost", Used),
        "withholding_check" => ("golden.tools.withholding", Used),
        "rsu_vest" => ("golden.tools.rsu", Used),
        "espp_purchase" => ("golden.tools.espp", Used),
        "estimate_tax" => ("golden.tax.estimate", Used),
        "set_prior_year_tax" => ("golden.tax.prior_year", Used),
        "holdings" => ("golden.investments.view", Opened),
        "add_holding" | "save_holdings" | "parse_holdings" | "add_manual_account"
        | "estimate_value" => ("golden.investments.edit", Used),
        "investment_checkup" => ("golden.investments.checkup", Used),
        "suggest_allocation" => ("golden.investments.allocate", Used),
        "harvest_plan" => ("golden.investments.harvest", Used),
        "watch_lists" => ("golden.watch_lists.view", Opened),
        "save_watch_lists" => ("golden.watch_lists.edit", Used),
        "vault_list" => ("golden.vault.view", Opened),
        "vault_add" => ("golden.vault.add", Used),
        "match_receipts" | "link_receipt" => ("golden.vault.match", Used),
        "set_business_enabled" => ("golden.business.enable", Used),
        "schedule_c" => ("golden.business.schedule_c", Opened),
        "quarterly_estimate" => ("golden.business.quarterly", Opened),
        "add_estimated_payment" => ("golden.business.estimated_payments", Used),
        "ask" => ("golden.chat.ask", Used),
        "set_ai_settings" | "set_model" => ("golden.ai.settings", Used),
        "suggest_categories" | "explain_result" => ("golden.ai.suggest", Used),
        "start_model_download" => ("golden.model.download", Used),
        "cancel_model_download" => ("golden.model.download", Abandoned),
        "bank_connect" | "bank_finish_link" => ("golden.bank.connect", Used),
        "bank_sync_all" => ("golden.bank.sync", Used),
        "bank_unlink" => ("golden.bank.unlink", Used),
        "bank_set_paused" => ("golden.bank.pause", Used),
        "activate_license" => ("golden.license.activate", Used),
        "open_checkout" => ("golden.license.buy", Used),
        "send_feedback" => ("golden.feedback.send", Used),
        "erase_all_data" => ("golden.data.erase", Used),
        "log_folder" => ("golden.help.log", Used),
        _ => return None,
    })
}

/// A feature id the app may report: in the catalog. (The service also checks the `backer.` id shape.)
pub fn known(id: &str) -> bool {
    CATALOG.contains(&id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    #[serde(default)]
    pub opened: u32,
    #[serde(default)]
    pub used: u32,
    #[serde(default)]
    pub abandoned: u32,
}

/// What the app keeps on this computer between summaries (usage.json in Golden's data folder).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct State {
    /// Day of first run, "YYYY-MM-DD". Only its ISO week is ever sent.
    #[serde(default)]
    pub first_day: Option<String>,
    /// Day the last summary was sent, "YYYY-MM-DD" (UTC).
    #[serde(default)]
    pub last_sent: Option<String>,
    /// Start time (unix seconds) of the newest backup run already counted.
    #[serde(default)]
    pub runs_counted_to: Option<i64>,
    #[serde(default)]
    pub counts: BTreeMap<String, Counts>,
    /// Feature id -> last day it was used, for the 7- and 30-day lists.
    #[serde(default)]
    pub last_used: BTreeMap<String, String>,
    #[serde(default)]
    pub errors: BTreeMap<String, u32>,
}

impl State {
    /// Counts one event. Unknown ids are ignored.
    pub fn mark(&mut self, id: &str, signal: Signal, today: &str) {
        if !known(id) {
            return;
        }
        let c = self.counts.entry(id.to_string()).or_default();
        match signal {
            Signal::Opened => c.opened = c.opened.saturating_add(1),
            Signal::Used => {
                c.used = c.used.saturating_add(1);
                self.last_used.insert(id.to_string(), today.to_string());
            }
            Signal::Abandoned => c.abandoned = c.abandoned.saturating_add(1),
        }
    }

    /// True when no summary was sent today (UTC).
    pub fn due(&self, today: &str) -> bool {
        self.last_sent.as_deref() != Some(today)
    }

    /// After the service accepted a summary (or refused it as malformed, so it is never retried in a loop).
    pub fn sent(&mut self, today: &str) {
        self.last_sent = Some(today.to_string());
        self.counts.clear();
        self.errors.clear();
        let cutoff = days_before(today, 30);
        self.last_used
            .retain(|_, d| cutoff.as_deref().is_none_or(|c| d.as_str() > c));
    }
}

/// `today` minus `n` days, as "YYYY-MM-DD".
fn days_before(today: &str, n: i64) -> Option<String> {
    let d: chrono::NaiveDate = today.parse().ok()?;
    Some((d - chrono::Duration::days(n)).to_string())
}

/// ISO week of a "YYYY-MM-DD" day, as "2026-W49".
pub fn iso_week(day: &str) -> Option<String> {
    use chrono::Datelike;
    let w = day.parse::<chrono::NaiveDate>().ok()?.iso_week();
    Some(format!("{}-W{:02}", w.year(), w.week()))
}

/// True when the accepted terms version includes these statistics (versions are dates, "YYYY-MM-DD").
pub fn terms_cover_usage(accepted_version: Option<&str>) -> bool {
    accepted_version.is_some_and(|v| v >= TERMS_VERSION)
}

/// What the app knows about itself when it builds a summary.
pub struct Facts<'a> {
    pub version: &'a str,
    /// "windows" | "macos" | "linux"
    pub os: &'a str,
    /// Major or major.minor only, for example "11" or "14.5".
    pub os_version: Option<String>,
    /// "x64" | "arm64" | "x86"
    pub arch: Option<&'a str>,
    /// "trial" | "paid" | "expired" | "none"
    pub license: &'a str,
    pub trial_day: Option<i64>,
    /// Short setting ids with short fixed values, for example `plaid` = `on`.
    pub settings: BTreeMap<String, String>,
}

/// The JSON summary to send for `today` ("YYYY-MM-DD", UTC).
pub fn summary(state: &State, facts: &Facts, today: &str) -> Value {
    let mut features = serde_json::Map::new();
    for (id, c) in &state.counts {
        let mut f = serde_json::Map::new();
        for (k, v) in [
            ("opened", c.opened),
            ("used", c.used),
            ("abandoned", c.abandoned),
        ] {
            if v > 0 {
                f.insert(k.into(), json!(v));
            }
        }
        if !f.is_empty() {
            features.insert(id.clone(), Value::Object(f));
        }
    }
    let within = |n| {
        let cutoff = days_before(today, n);
        state
            .last_used
            .iter()
            .filter(|(_, d)| cutoff.as_deref().is_none_or(|c| d.as_str() > c))
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    };
    let mut v = json!({
        "app": "golden",
        "version": facts.version,
        "os": facts.os,
        "license": facts.license,
        "features": features,
        "used_7d": within(7),
        "used_30d": within(30),
        "settings": facts.settings,
    });
    if let Some(osv) = &facts.os_version {
        v["os_version"] = json!(osv);
    }
    if let Some(a) = facts.arch {
        v["arch"] = json!(a);
    }
    if facts.license == "trial" {
        if let Some(d) = facts.trial_day {
            v["trial_day"] = json!(d.clamp(0, 90));
        }
    }
    if let Some(w) = state.first_day.as_deref().and_then(iso_week) {
        v["install_week"] = json!(w);
    }
    if !state.errors.is_empty() {
        v["errors"] = json!(state.errors);
    }
    v
}

/// Today's date in UTC, "YYYY-MM-DD": the day a summary belongs to.
pub fn today_utc() -> String {
    chrono::Utc::now().date_naive().to_string()
}

/// License type for the summary from Golden's license state ("trial", "licensed" or "expired"): (license, trial day).
pub fn license_of(
    state: &str,
    days_left: Option<i64>,
    trial_days: i64,
) -> (&'static str, Option<i64>) {
    match state {
        "licensed" => ("paid", None),
        "trial" => ("trial", days_left.map(|left| (trial_days - left).max(0))),
        "expired" => ("expired", None),
        _ => ("none", None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts<'static> {
        Facts {
            version: "1.0.0",
            os: "macos",
            os_version: None,
            arch: Some("arm64"),
            license: "trial",
            trial_day: Some(3),
            settings: BTreeMap::from([("plaid".to_string(), "off".to_string())]),
        }
    }

    #[test]
    fn catalog_ids_have_the_service_shape_and_every_mapping_is_in_it() {
        let mut seen = std::collections::HashSet::new();
        for id in CATALOG {
            assert!(seen.insert(id), "{id} twice");
            let parts: Vec<&str> = id.split('.').collect();
            assert_eq!(parts[0], "golden");
            assert!((2..=6).contains(&parts.len()));
            for p in &parts[1..] {
                assert!(
                    !p.is_empty()
                        && p.len() <= 24
                        && p.chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                    "{id}"
                );
            }
        }
        let names = [
            "transactions",
            "set_category",
            "import_statement",
            "stop_watching",
            "read_paystub",
            "export_backup",
            "budget_status",
            "set_cancel_mark",
            "close_month",
            "reopen_month",
            "run_plan",
            "undo_make_plan",
            "compare_scenarios",
            "whatif",
            "ss_explore",
            "backtest",
            "estimate_tax",
            "holdings",
            "harvest_plan",
            "vault_add",
            "schedule_c",
            "ask",
            "start_model_download",
            "bank_connect",
            "bank_set_paused",
            "open_checkout",
            "erase_all_data",
            "log_folder",
        ];
        let mut used = std::collections::HashSet::new();
        for n in names {
            let (id, _) = command_feature(n).unwrap();
            assert!(known(id), "{id}");
            used.insert(id);
        }
        for polled in [
            "license_status",
            "terms_acceptance",
            "model_progress",
            "app_info",
            "client_log",
            "category_choices",
            "connections",
        ] {
            assert!(command_feature(polled).is_none(), "{polled}");
        }
    }

    #[test]
    fn summary_has_counts_reach_and_nothing_financial() {
        let mut s = State {
            first_day: Some("2026-11-27".into()),
            ..State::default()
        };
        s.mark("golden.plan.run", Signal::Used, "2026-12-05");
        s.mark("golden.budgets.view", Signal::Opened, "2026-12-05");
        s.mark("golden.model.download", Signal::Abandoned, "2026-12-05");
        s.mark("not.in.catalog", Signal::Used, "2026-12-05");
        s.last_used
            .insert("golden.tax.estimate".into(), "2026-11-20".into());
        let v = summary(&s, &facts(), "2026-12-05");
        assert_eq!(v["app"], "golden");
        assert_eq!(
            v["features"],
            json!({"golden.budgets.view": {"opened": 1}, "golden.model.download": {"abandoned": 1}, "golden.plan.run": {"used": 1}})
        );
        assert_eq!(v["used_7d"], json!(["golden.plan.run"]));
        assert_eq!(
            v["used_30d"],
            json!(["golden.plan.run", "golden.tax.estimate"])
        );
        assert_eq!(v["install_week"], "2026-W48");
        assert_eq!(v["settings"], json!({"plaid": "off"}));
        for k in ["install_id", "email", "key", "amount", "account"] {
            assert!(v.get(k).is_none());
        }
    }

    #[test]
    fn once_a_day_and_old_dates_pruned() {
        let mut s = State::default();
        assert!(s.due("2026-12-05"));
        s.mark("golden.plan.run", Signal::Used, "2026-12-05");
        s.last_used
            .insert("golden.tax.estimate".into(), "2026-10-01".into());
        s.sent("2026-12-05");
        assert!(!s.due("2026-12-05"));
        assert!(s.due("2026-12-06"));
        assert!(s.counts.is_empty());
        assert_eq!(
            s.last_used.keys().collect::<Vec<_>>(),
            vec!["golden.plan.run"]
        );
    }

    #[test]
    fn only_terms_that_include_the_statistics_allow_sending() {
        assert!(!terms_cover_usage(None));
        assert!(!terms_cover_usage(Some("2026-11-28")));
        assert!(terms_cover_usage(Some("2026-12-05")));
        assert!(terms_cover_usage(Some("2027-01-10")));
    }

    #[test]
    fn license_types() {
        assert_eq!(license_of("trial", Some(10), 14), ("trial", Some(4)));
        assert_eq!(license_of("licensed", None, 14), ("paid", None));
        assert_eq!(license_of("expired", None, 14), ("expired", None));
    }

    #[test]
    fn internal_marker_marks_our_machine() {
        let dir = std::env::temp_dir().join(format!("ht-internal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!our_machine_in(&dir));
        std::fs::write(dir.join(INTERNAL_MARKER), b"").unwrap();
        assert!(our_machine_in(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
