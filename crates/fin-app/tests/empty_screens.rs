//! What every screen's data commands return on a brand-new, empty database, saved as a JSON
//! fixture the desktop app's tests render every screen from
//! (apps/desktop/src/test/empty-db.json). Those tests fail on any dollar figure, so a screen that
//! invents money when there is none (example goals, a sample household) is caught whether the
//! figure comes from here or from the screen's own code.
//!
//! The fixture must match what the app really returns: this test fails when it drifts. After a
//! deliberate change, rebuild it with `UPDATE_EMPTY_FIXTURE=1 cargo test -p fin-app --test
//! empty_screens`. A new screen's load commands go in `responses` (the desktop test names any it
//! is missing).
use fin_app::App;
use fin_core::NaiveDate;
use serde::Serialize;
use serde_json::{json, Map, Value};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
}

/// A command's answer; a refusal (some screens say "import a statement first") is kept as
/// `{"__error": "..."}` and the desktop tests reject the call with that text.
fn v<T: Serialize>(r: Result<T, String>) -> Value {
    match r {
        Ok(x) => serde_json::to_value(x).unwrap(),
        Err(e) => json!({ "__error": e }),
    }
}

/// Each command a screen calls when it opens, as the Tauri command of the same name answers it.
fn responses(a: &App) -> Map<String, Value> {
    let day = "2026-12-16";
    let (from, to) = ("2026-01-01", "2026-12-31");
    let mut m = Map::new();
    let mut put = |k: &str, val: Value| {
        m.insert(k.into(), val);
    };
    put("accounts", v(a.accounts()));
    put("all_transactions", v(a.all_transactions(from, to)));
    put("assumptions", v(a.assumptions()));
    put("balance_sheet", v(a.balance_sheet()));
    put("bank_items", v(a.bank_items()));
    put(
        "budget_grid",
        v(a.budget_grid("2026-12-01", "month", 6, None)),
    );
    put("budget_status", v(a.side_budget_status(day, "month", None)));
    put("business_enabled", json!(a.business_enabled()));
    put("cancel_marks", v(a.cancel_marks()));
    put(
        "cash_flow",
        v(a.side_cash_flow_str(from, to, "month", None)),
    );
    put(
        "categories",
        v(a.side_categories_str(day, "month", false, None)),
    );
    put("category_choices", v(a.category_choices()));
    put(
        "category_overview",
        v(a.category_overview(day, "month", None)),
    );
    put("category_parents", json!(a.category_parents()));
    put("dashboard_layout", v(a.dashboard_layout()));
    put("debt_plan", v(a.debt_plan(0)));
    put("estate_documents", v(a.estate_documents()));
    put("estate_report", v(a.estate_report(None, today())));
    put("filing_log", v(a.filing_log()));
    put("glide_path", v(a.glide_path(None)));
    put("forecast", v(a.forecast(12)));
    put("gains_from_documents", v(a.gains_from_documents(2026)));
    put("goals", v(a.goals()));
    put("holdings", v(a.holdings()));
    put("household", v(a.viewed_household()));
    put("household_is_saved", v(a.household_is_saved()));
    put("household_status", v(a.sync_household_status()));
    put("insights", v(a.insights()));
    put("match_bills", v(a.match_bills()));
    put("match_receipts", v(a.match_receipts()));
    put("mine_yours_ours", v(a.mine_yours_ours(from, to)));
    put("mortgage_tax_year", v(a.mortgage_tax_year()));
    put("net_worth_history", v(a.net_worth_history(12)));
    put(
        "net_worth_series",
        v(a.net_worth_series_str("month", 12, None, None)),
    );
    put("option_grants", v(a.option_grants()));
    put("options_summary", v(a.options_summary()));
    put("owner_choices", v(a.owner_choices()));
    put("pay_down", v(a.pay_down(None, None)));
    put("plan_from_books", v(a.plan_from_books()));
    put("plan_needs_setup", v(a.plan_needs_setup()));
    put(
        "plan_cards",
        v(a.prepare_plan_cards(today()).map(|p| p.run(200))),
    );
    put("plan_summary", v(a.plan_summary()));
    put("progress", v(a.progress()));
    put("receipt_folder", v(a.receipt_folder()));
    put("recurring", v(a.recurring(from, to)));
    put("refine_plan", v(a.refine_plan()));
    put("saved_views", v(a.saved_views()));
    put("setup_progress", v(a.setup_progress()));
    put("spending_pace", v(a.spending_pace_str(day)));
    put("student_loan_candidates", v(a.student_loan_candidates()));
    put("student_loans_view", v(a.student_loans_view()));
    put("tax_law", v(a.tax_law(None)));
    put("transactions", v(a.transactions(from, to, false)));
    put("vault_list", v(a.vault_list("")));
    put("viewed_plan", v(a.viewed_plan()));
    put("watch_lists", v(a.watch_lists()));
    put("watched_folders", v(a.watched_folders()));
    put("weekly_recap", v(a.weekly_recap()));
    put("withholding_check", v(a.withholding_check()));
    put("yearly_returns", v(a.yearly_returns()));
    m
}

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/desktop/src/test/empty-db.json"
);

#[test]
fn empty_database_fixture_matches_the_app() {
    let a = App::in_memory().unwrap().with_clock(today);
    let got = Value::Object(responses(&a));
    let text = serde_json::to_string_pretty(&got).unwrap() + "\n";
    if std::env::var_os("UPDATE_EMPTY_FIXTURE").is_some() {
        std::fs::write(FIXTURE, &text).unwrap();
        return;
    }
    // Compared as text: floats need not survive a parse exactly. Line endings are normalised
    // for Windows checkouts.
    let saved = std::fs::read_to_string(FIXTURE)
        .expect("fixture exists; build it with UPDATE_EMPTY_FIXTURE=1")
        .replace("\r\n", "\n");
    assert!(text == saved, "apps/desktop/src/test/empty-db.json is out of date: rebuild it with UPDATE_EMPTY_FIXTURE=1 cargo test -p fin-app --test empty_screens");
}

/// Amounts set by law, not the person's money (the estate tax exemption).
const LAW: &[&str] = &["federalExemptionCents"];

/// No money anywhere in what an empty database answers: every field named like an amount is 0
/// or missing. Rates, ages and settings are not money and may hold defaults.
#[test]
fn an_empty_database_answers_with_no_money() {
    let a = App::in_memory().unwrap().with_clock(today);
    let mut bad = vec![];
    for (cmd, val) in responses(&a) {
        // The plan screens are gated: they say "Set up your plan" and show no figures (see
        // data_integrity.rs), and the household is the starter with no money.
        if matches!(
            cmd.as_str(),
            "plan_summary" | "plan_cards" | "household" | "assumptions" | "plan_from_books"
        ) {
            continue;
        }
        walk(&cmd, &val, &mut bad);
    }
    assert!(bad.is_empty(), "money on an empty database: {bad:#?}");
}

fn walk(path: &str, v: &Value, bad: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                let p = format!("{path}.{k}");
                if (k.ends_with("Cents") || k.ends_with("_cents")) && !LAW.contains(&k.as_str()) {
                    if let Some(n) = x.as_i64() {
                        if n != 0 {
                            bad.push(format!("{p} = {n}"));
                        }
                    }
                }
                walk(&p, x, bad);
            }
        }
        Value::Array(xs) => {
            for (i, x) in xs.iter().enumerate() {
                walk(&format!("{path}[{i}]"), x, bad);
            }
        }
        _ => {}
    }
}
