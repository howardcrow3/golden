use fin_app::transactions::SplitPart;
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const CSV: &str = "Date,Description,Amount\n12/01/2026,CORNER CAFE,-40.00\n12/02/2026,HARDWARE HUT,-90.00\n12/05/2026,HARDWARE HUT,90.00\n12/06/2026,GROCER,-60.00\n";

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 14));
    a.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    a
}

fn find(a: &App, payee: &str) -> Option<fin_app::transactions::TxnRow> {
    a.transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.payee == payee)
}

#[test]
fn a_deleted_line_waits_in_recently_deleted_and_comes_back_whole() {
    let mut a = app();
    let cafe = find(&a, "CORNER CAFE").unwrap();
    a.set_splits(
        cafe.id,
        vec![
            SplitPart {
                category: "Dining".into(),
                cents: -2500,
                side: None,
            },
            SplitPart {
                category: "Groceries".into(),
                cents: -1500,
                side: None,
            },
        ],
    )
    .unwrap();
    assert_eq!(a.delete_transactions(&[cafe.id]).unwrap(), 1);
    assert!(find(&a, "CORNER CAFE").is_none());
    let trash = a.recently_deleted().unwrap();
    assert_eq!(trash.len(), 1);
    assert_eq!(
        (
            trash[0].payee.as_str(),
            trash[0].cents,
            trash[0].deleted_at.as_str()
        ),
        ("CORNER CAFE", -4000, "2026-12-14")
    );
    assert_eq!(trash[0].account, "Checking");

    // Importing the same statement again doesn't bring it back.
    a.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    assert!(find(&a, "CORNER CAFE").is_none());

    a.restore_transaction(cafe.id).unwrap();
    let back = find(&a, "CORNER CAFE").unwrap();
    assert_eq!(back.id, cafe.id);
    assert_eq!(back.splits.len(), 2);
    assert!(a.recently_deleted().unwrap().is_empty());
    assert!(a.restore_transaction(cafe.id).is_err());
    // And a second import still adds nothing, so it is never counted twice.
    a.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    let n = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .iter()
        .filter(|t| t.payee == "CORNER CAFE")
        .count();
    assert_eq!(n, 1);
}

#[test]
fn deleting_a_refund_makes_the_purchase_count_again_and_restoring_pairs_them() {
    let mut a = app();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let buy = rows
        .iter()
        .find(|t| t.payee == "HARDWARE HUT" && t.amount_cents < 0)
        .unwrap()
        .id;
    let refund = rows
        .iter()
        .find(|t| t.payee == "HARDWARE HUT" && t.amount_cents > 0)
        .unwrap()
        .id;
    let refunded = |a: &App, id| {
        a.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .into_iter()
            .find(|t| t.id == id)
            .unwrap()
            .refunded
    };
    assert!(refunded(&a, buy));
    a.delete_transactions(&[refund]).unwrap();
    assert!(!refunded(&a, buy), "the purchase counts as spending again");
    a.restore_transaction(refund).unwrap();
    assert!(refunded(&a, buy) && refunded(&a, refund));
}

#[test]
fn lines_are_kept_for_30_days() {
    let mut a = app();
    let g = find(&a, "GROCER").unwrap().id;
    a.delete_transactions(&[g]).unwrap();
    let later = a.with_clock(|| d(2027, 1, 14));
    assert!(later.recently_deleted().unwrap().is_empty());
}
