use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const CSV: &str = "Date,Description,Amount\n\
12/01/2026,AMAZON.COM*MK1234,-20.00\n\
12/02/2026,AMAZON.COM*ZZ9876,-30.00\n\
12/03/2026,AMZN Mktp US*2K4,-15.00\n\
12/04/2026,STARBUCKS STORE 5531,-5.00\n\
12/05/2026,CORNER CAFE,-9.00\n";

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 14));
    a.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    a
}

#[test]
fn look_alike_names_are_suggested_and_merge_into_one() {
    let mut a = app();
    let groups = a.merchant_lookalikes().unwrap();
    assert_eq!(groups.len(), 1, "{groups:?}");
    let g = &groups[0];
    let names: Vec<&str> = g.names.iter().map(|n| n.name.as_str()).collect();
    assert!(names.contains(&"AMZN Mktp US*2K4"), "{names:?}");
    assert_eq!(g.names.len(), 3);

    let all: Vec<String> = g.names.iter().map(|n| n.name.clone()).collect();
    let changed = a.merge_merchants(&all, "Amazon").unwrap();
    assert_eq!(changed, 3);
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let amazon = rows
        .iter()
        .filter(|r| r.merchant.as_deref() == Some("Amazon"))
        .count();
    assert_eq!(amazon, 3);
    assert!(a.merchant_lookalikes().unwrap().is_empty());

    // A later statement with the same bank text is shown under the kept name too.
    a.import_statement(
        "Date,Description,Amount\n12/10/2026,AMZN Mktp US*7Q1,-11.00\n".as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let new = rows
        .iter()
        .find(|r| r.payee.starts_with("AMZN Mktp US*7Q1"))
        .unwrap();
    assert_eq!(new.merchant.as_deref(), Some("Amazon"));
}

#[test]
fn a_dismissed_suggestion_stays_away() {
    let a = app();
    let g = a.merchant_lookalikes().unwrap().remove(0);
    a.dismiss_lookalike(&g.key).unwrap();
    assert!(a.merchant_lookalikes().unwrap().is_empty());
}
