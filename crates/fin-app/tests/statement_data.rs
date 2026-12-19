//! Investment statements create and update accounts, values and holdings, and their activity
//! goes through the shared duplicate checks, so adding a statement twice (or after the same
//! lines came in another way) changes nothing.
use fin_app::App;
use fin_core::NaiveDate;
use fin_ingest::brokerage::parse;

const COMBINED: &str = include_str!("../../fin-ingest/testdata/fidelity_combined.txt");

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 2, 10).unwrap())
}

fn balance(a: &App, name: &str) -> i64 {
    a.accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == name)
        .unwrap_or_else(|| panic!("no account {name}"))
        .balance_cents
}

#[test]
fn a_combined_statement_creates_its_accounts_with_values_holdings_and_activity() {
    let mut a = app();
    let c = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    let names: Vec<&str> = c.accounts.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Fidelity Brokerage 0645",
            "Fidelity Joint brokerage 8397",
            "Fidelity Roth IRA 2388"
        ]
    );
    assert!(c.accounts.iter().all(|x| x.created));
    let kinds: Vec<String> = a.accounts().unwrap().into_iter().map(|x| x.kind).collect();
    assert_eq!(kinds, ["investment", "investment", "retirement"]);
    // Each account shows the statement's ending value.
    assert_eq!(balance(&a, "Fidelity Brokerage 0645"), 5_123_456);
    assert_eq!(balance(&a, "Fidelity Joint brokerage 8397"), 2_050_000);
    assert_eq!(balance(&a, "Fidelity Roth IRA 2388"), 10_191_976);
    assert_eq!(c.accounts[0].value_cents, Some(5_123_456));
    assert_eq!(c.accounts[0].value_day.as_deref(), Some("2026-01-31"));
    // Holdings are listed under their account.
    let h = a.holdings().unwrap();
    assert_eq!(h.len(), 6);
    let first = c.accounts[0].account_id;
    assert_eq!(h.iter().filter(|x| x.account_id == Some(first)).count(), 3);
    let apple = h
        .iter()
        .find(|x| x.ticker.as_deref() == Some("AAPL"))
        .unwrap();
    assert_eq!(apple.value_cents, 2_300_000);
    assert_eq!(apple.shares, Some(100.0));
    // Activity came in: 6 + 1 + 2 lines.
    let added: Vec<usize> = c.accounts.iter().map(|x| x.added).collect();
    assert_eq!(added, [6, 1, 2]);
    // No family saved yet, so everyone named is suggested once.
    let people: Vec<(&str, &str)> = c
        .people
        .iter()
        .map(|p| (p.name.as_str(), p.role.as_str()))
        .collect();
    assert_eq!(
        people,
        [("Alex Sample", "owner"), ("Jordan Sample", "beneficiary")]
    );
    assert_eq!(c.people[1].accounts.len(), 2);
}

#[test]
fn the_same_statement_again_adds_nothing() {
    let mut a = app();
    let st = parse(COMBINED).unwrap();
    a.import_investment_statement(&st).unwrap();
    let again = a.import_investment_statement(&st).unwrap();
    assert!(again.accounts.iter().all(|x| !x.created && x.added == 0));
    let dups: Vec<usize> = again.accounts.iter().map(|x| x.duplicates).collect();
    assert_eq!(dups, [6, 1, 2]);
    assert_eq!(a.accounts().unwrap().len(), 3);
    assert_eq!(a.holdings().unwrap().len(), 6);
    assert_eq!(balance(&a, "Fidelity Brokerage 0645"), 5_123_456);
}

#[test]
fn an_account_already_in_golden_is_used_and_a_line_entered_by_hand_is_not_counted_twice() {
    let mut a = app();
    let id = a
        .add_manual_account("My Fidelity 0645", "Brokerage", 0)
        .unwrap();
    a.add_transaction(
        id,
        "2026-01-05",
        100_000,
        "Transfer in",
        None,
        "from checking",
    )
    .unwrap();
    let c = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    assert_eq!(c.accounts[0].account_id, id);
    assert!(!c.accounts[0].created);
    assert_eq!(c.accounts[0].name, "My Fidelity 0645");
    // The hand-entered deposit became the statement's line: six lines in all, not seven.
    let lines = a
        .all_transactions("2025-01-01", "2027-01-01")
        .unwrap()
        .into_iter()
        .filter(|t| t.account == "My Fidelity 0645")
        .count();
    assert_eq!(lines, 6);
    assert_eq!(balance(&a, "My Fidelity 0645"), 5_123_456);
}

#[test]
fn an_older_statement_adds_its_activity_but_leaves_the_newer_value() {
    let mut a = app();
    a.import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    let dec = COMBINED
        .replace(
            "January 1, 2026 - January 31, 2026",
            "December 1, 2025 - December 31, 2025",
        )
        .replace("$51,234.56 $51,234.56", "$40,000.00 $40,000.00")
        .replace("01/", "12/");
    let c = a
        .import_investment_statement(&parse(&dec).unwrap())
        .unwrap();
    assert_eq!(c.accounts[0].value_cents, None);
    assert_eq!(c.accounts[0].holdings, 0);
    assert!(c.accounts[0].added > 0);
    // The January value still stands, plus nothing: December's lines are before it.
    assert_eq!(balance(&a, "Fidelity Brokerage 0645"), 5_123_456);
}

#[test]
fn owners_in_the_family_own_their_accounts_and_only_new_people_are_suggested() {
    let mut a = app();
    let mut h = fin_app::household::Household::sample();
    h.people[0].name = "Alex Sample".into();
    a.save_household(&h).unwrap();
    let c = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    assert_eq!(c.accounts[0].owner.as_deref(), Some("Alex Sample"));
    assert_eq!(c.accounts[1].owner.as_deref(), Some("Joint"));
    let person = a.household().unwrap().people[0].id.clone();
    let accts = a.accounts().unwrap();
    assert_eq!(accts[0].owner, person);
    assert_eq!(accts[1].owner, "joint");
    let people: Vec<(&str, &str)> = c
        .people
        .iter()
        .map(|p| (p.name.as_str(), p.role.as_str()))
        .collect();
    assert_eq!(people, [("Jordan Sample", "beneficiary")]);
}

#[test]
fn undo_takes_a_statement_back_out() {
    let mut a = app();
    let id = a
        .add_manual_account("My Fidelity 0645", "Brokerage", 1_000)
        .unwrap();
    let c = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    assert!(a.undo_statement_import(&c.id).unwrap());
    let accts = a.accounts().unwrap();
    assert_eq!(accts.len(), 1, "the accounts it made are gone");
    assert_eq!(accts[0].id, id);
    assert_eq!(accts[0].balance_cents, 1_000);
    assert!(a.holdings().unwrap().is_empty());
    assert!(!a.undo_statement_import(&c.id).unwrap(), "only once");
    // And it can come in again.
    let again = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    assert_eq!(again.accounts[0].added, 6);
}

#[test]
fn undo_leaves_a_closed_month_alone() {
    let mut a = app();
    let c = a
        .import_investment_statement(&parse(COMBINED).unwrap())
        .unwrap();
    a.close_month("2026-01").unwrap();
    let err = a.undo_statement_import(&c.id).unwrap_err();
    assert!(err.contains("closed"), "{err}");
    assert_eq!(a.accounts().unwrap().len(), 3);
}

/// Laid out like Fidelity's real text (made-up person and figures).
const GLUED: &str = include_str!("../../fin-ingest/testdata/fidelity_glued_layout.txt");

#[test]
fn a_statement_laid_out_like_fidelitys_real_text_loads_its_value_and_holdings() {
    let mut a = app();
    let c = a
        .import_investment_statement(&parse(GLUED).unwrap())
        .unwrap();
    assert_eq!(c.accounts[0].name, "Fidelity Joint brokerage 1234");
    assert_eq!(balance(&a, "Fidelity Joint brokerage 1234"), 201_320);
    let held: i64 = a.holdings().unwrap().iter().map(|h| h.value_cents).sum();
    assert_eq!(held, 201_320);
    // The wire out goes to a Wells Fargo account Golden has no statement for: that account is
    // made, the $500 arrives there, and both sides count as a transfer, not spending.
    assert_eq!(c.accounts.len(), 2);
    assert_eq!(c.accounts[1].name, "Wells Fargo 9999");
    assert!(c.accounts[1].created);
    assert_eq!(balance(&a, "Wells Fargo 9999"), 50_000);
    let rows = a.transactions("2026-01-01", "2026-01-31", false).unwrap();
    let wire: Vec<_> = rows
        .iter()
        .filter(|r| r.amount_cents.abs() == 50_000)
        .collect();
    assert_eq!(wire.len(), 2, "{rows:#?}");
    assert!(
        wire.iter()
            .all(|r| r.category.as_deref() == Some("Transfer")),
        "{wire:#?}"
    );
    // Its statement page is the Fidelity one, so the Wells Fargo account is marked as needing one.
    let review = a.accounts_review().unwrap();
    let wf = review
        .accounts
        .iter()
        .find(|x| x.name == "Wells Fargo 9999")
        .unwrap();
    assert!(wf
        .needs
        .as_deref()
        .is_some_and(|n| n.contains("Wells Fargo statement")));
}
