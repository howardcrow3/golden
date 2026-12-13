use fin_app::transactions::SplitPart;
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn app() -> (App, i64) {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 14));
    let csv =
        "Date,Description,Amount\n12/01/2026,CORNER CAFE,-40.00\n12/02/2026,CORNER CAFE,-12.00\n";
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let id = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.amount_cents == -4000)
        .unwrap()
        .id;
    (a, id)
}

fn other(a: &App, id: i64) -> i64 {
    a.transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.id != id)
        .unwrap()
        .id
}

#[test]
fn every_change_is_listed_with_who_made_it() {
    let (mut a, id) = app();
    let h = a.transaction_history(id).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(
        (h[0].what.as_str(), h[0].who.as_str()),
        ("Added from a statement", "Statement import")
    );

    let rec = a.set_category(id, "Dining", true).unwrap();
    assert_eq!(rec.also_updated, 1);
    a.set_hidden(id, true).unwrap();
    a.set_splits(
        id,
        vec![
            SplitPart {
                category: "Dining".into(),
                cents: -3000,
                side: None,
            },
            SplitPart {
                category: "Groceries".into(),
                cents: -1000,
                side: None,
            },
        ],
    )
    .unwrap();
    let h = a.transaction_history(id).unwrap();
    let whats: Vec<&str> = h.iter().map(|e| e.what.as_str()).collect();
    assert_eq!(whats[0], "Split: not split → Dining 30.00, Groceries 10.00");
    assert_eq!(whats[1], "Hidden from spending, income and budgets");
    assert_eq!(whats[2], "Category: no category → Dining");
    assert!(h.iter().take(3).all(|e| e.who == "You"));

    // The other line was filed by the rule the first change taught.
    let o = a.transaction_history(other(&a, id)).unwrap();
    assert_eq!(
        (o[0].what.as_str(), o[0].who.as_str()),
        ("Category: no category → Dining", "A rule")
    );
}

#[test]
fn undo_puts_one_change_back_while_the_line_still_holds_it() {
    let (mut a, id) = app();
    a.set_category(id, "Dining", false).unwrap();
    a.set_category(id, "Coffee", false).unwrap();
    let h = a.transaction_history(id).unwrap();
    assert!(h[0].can_undo, "the newest category change");
    assert!(!h[1].can_undo, "an older change to the same field");
    a.undo_history(h[0].id).unwrap();
    let row = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap();
    assert_eq!(row.category.as_deref(), Some("Dining"));
    let h = a.transaction_history(id).unwrap();
    assert_eq!(h[0].what, "Category: Coffee → Dining");
    assert!(a.undo_history(h[2].id).is_err());
}

#[test]
fn a_restored_line_keeps_its_history() {
    let (mut a, id) = app();
    a.set_category(id, "Dining", false).unwrap();
    a.delete_transactions(&[id]).unwrap();
    a.restore_transaction(id).unwrap();
    let h = a.transaction_history(id).unwrap();
    assert_eq!(h[0].what, "Restored from Recently deleted");
    assert!(h.iter().any(|e| e.what == "Category: no category → Dining"));
}
