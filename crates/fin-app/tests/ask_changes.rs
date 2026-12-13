use fin_app::proposals::{ProposedChange, Status};
use fin_app::transactions::SplitPart;
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Six months of history: groceries every month (filed by the built-in rules), a taco place
/// filed by hand twice without remembering, and a warehouse store split by hand once.
fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 7, 15));
    let mut csv = String::from("Date,Description,Amount\n");
    for m in 1..=6 {
        csv += &format!("{m:02}/03/2026,WHOLE FOODS MARKET,-{}.00\n", 300 + m);
    }
    csv += "02/10/2026,TACO PLACE,-20.00\n05/10/2026,TACO PLACE,-24.00\n";
    csv += "03/12/2026,BIG BOX STORE,-100.00\n06/12/2026,BIG BOX STORE,-50.00\n";
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    for r in rows.iter().filter(|r| r.payee == "TACO PLACE") {
        a.set_category(r.id, "Dining", false).unwrap();
    }
    let big = rows
        .iter()
        .find(|r| r.payee == "BIG BOX STORE" && r.amount_cents == -10_000)
        .unwrap();
    a.set_splits(
        big.id,
        vec![
            SplitPart {
                category: "Groceries".into(),
                cents: -6_000,
                side: None,
            },
            SplitPart {
                category: "Household".into(),
                cents: -4_000,
                side: None,
            },
        ],
    )
    .unwrap();
    a
}

#[test]
fn a_tidy_up_request_returns_one_batch_of_rule_split_and_budget_changes() {
    let mut a = app();
    let b = a
        .ask_for_changes("Tidy up my transactions")
        .unwrap()
        .unwrap();
    let kinds: Vec<&ProposedChange> = b.proposals.iter().map(|p| &p.change).collect();
    assert!(kinds
        .iter()
        .any(|c| matches!(c, ProposedChange::Rule { category, .. } if category == "Dining")));
    let split = kinds
        .iter()
        .find_map(|c| match c {
            ProposedChange::Split { parts, .. } => Some(parts.clone()),
            _ => None,
        })
        .expect("the other big box line is split like the first");
    assert_eq!(
        split.iter().map(|p| p.cents).collect::<Vec<_>>(),
        vec![-3_000, -2_000]
    );
    assert!(kinds
        .iter()
        .any(|c| matches!(c, ProposedChange::Budget { category, .. } if category == "Groceries")));
    assert!(b
        .proposals
        .iter()
        .all(|p| p.batch.as_deref() == Some(b.id.as_str())));
    // Nothing changed yet.
    assert!(a.budgets().unwrap().monthly.is_empty());
}

#[test]
fn approving_some_applies_them_and_declines_the_rest() {
    let mut a = app();
    let b = a
        .ask_for_changes("suggest rules and budgets")
        .unwrap()
        .unwrap();
    assert!(b
        .proposals
        .iter()
        .all(|p| !matches!(p.change, ProposedChange::Split { .. })));
    let rule = b
        .proposals
        .iter()
        .find(|p| matches!(p.change, ProposedChange::Rule { .. }))
        .unwrap();
    let out = a
        .decide_batch(&b.id, std::slice::from_ref(&rule.id))
        .unwrap();
    assert_eq!((out.approved, out.declined), (1, b.proposals.len() - 1));
    assert!(out.failed.is_empty());
    assert!(a.budgets().unwrap().monthly.is_empty());
    let decided: Vec<_> = a
        .proposals()
        .unwrap()
        .into_iter()
        .filter(|p| p.batch.as_deref() == Some(b.id.as_str()))
        .collect();
    assert_eq!(
        decided
            .iter()
            .filter(|p| p.status == Status::Approved)
            .count(),
        1
    );
    // The remembered rule files new taco lines.
    a.import_statement(
        b"Date,Description,Amount\n07/01/2026,TACO PLACE,-18.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let rows = a.transactions("2026-07-01", "2026-07-31", false).unwrap();
    assert_eq!(rows[0].category.as_deref(), Some("Dining"));
    assert!(a.decide_batch(&b.id, &[]).is_err(), "already decided");
}

#[test]
fn a_new_batch_sets_aside_the_last_one_and_works_with_assistant_suggestions_off() {
    let mut a = app();
    assert!(!a.suggestions_allowed().unwrap());
    let first = a.ask_for_changes("suggest budgets").unwrap().unwrap();
    let second = a.ask_for_changes("suggest budgets").unwrap().unwrap();
    assert_ne!(first.id, second.id);
    assert!(a
        .pending_proposals()
        .unwrap()
        .iter()
        .all(|p| p.batch.as_deref() == Some(second.id.as_str())));
}
