use fin_app::csv_mapping::ColumnPick;
use fin_app::App;
use fin_core::NaiveDate;

const ODD: &str =
    "When,Who,Paid,Received\n10/01/2026,ACME PAYROLL,,5000.00\n10/03/2026,CORNER GROCER,82.10,\n";

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 11, 16).unwrap())
}

#[test]
fn an_unrecognised_csv_is_refused_then_imported_with_picked_columns() {
    let mut a = app();
    assert!(a
        .import_file("odd.csv", ODD.as_bytes(), "Checking", "checking")
        .is_err());
    let p = a.csv_preview(ODD.as_bytes()).unwrap();
    assert_eq!(p.headers, vec!["When", "Who", "Paid", "Received"]);
    assert_eq!(p.rows.len(), 2);
    assert_eq!(
        p.guess,
        ColumnPick {
            date: Some(0),
            description: Some(1),
            amount: None,
            debit: Some(2),
            credit: Some(3),
        }
    );
    let r = a
        .import_file_mapped("odd.csv", ODD.as_bytes(), "Checking", "checking", &p.guess)
        .unwrap();
    assert_eq!(r.added, 2);
    let rows = a.transactions("2026-10-01", "2026-10-31", false).unwrap();
    let grocer = rows.iter().find(|t| t.payee == "CORNER GROCER").unwrap();
    assert_eq!(grocer.amount_cents, -8_210);
    // The same file again adds nothing.
    let again = a
        .import_file_mapped("odd.csv", ODD.as_bytes(), "Checking", "checking", &p.guess)
        .unwrap();
    assert_eq!(again.added, 0);
}

#[test]
fn bad_picks_are_refused() {
    let mut a = app();
    let none = ColumnPick::default();
    assert!(a
        .import_file_mapped("odd.csv", ODD.as_bytes(), "Checking", "checking", &none)
        .unwrap_err()
        .contains("date"));
    let no_amount = ColumnPick {
        date: Some(0),
        ..Default::default()
    };
    assert!(a
        .import_file_mapped(
            "odd.csv",
            ODD.as_bytes(),
            "Checking",
            "checking",
            &no_amount
        )
        .unwrap_err()
        .contains("amount"));
    let twice = ColumnPick {
        date: Some(0),
        amount: Some(0),
        ..Default::default()
    };
    assert!(a
        .import_file_mapped("odd.csv", ODD.as_bytes(), "Checking", "checking", &twice)
        .unwrap_err()
        .contains("once"));
    let outside = ColumnPick {
        date: Some(9),
        amount: Some(2),
        ..Default::default()
    };
    assert!(a
        .import_file_mapped("odd.csv", ODD.as_bytes(), "Checking", "checking", &outside)
        .is_err());
    assert!(a.csv_preview(b"just one line of text").is_err());
}
