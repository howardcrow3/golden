use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Monday 14 December 2026. Last week (7 to 13 Dec) cost $150; the week before $125 (with a fee).
fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 14));
    let mut csv = String::from("Date,Description,Amount\n");
    // A streaming plan that went from $10 to $15, paid on the 18th.
    for (m, amt) in [(8, 10), (9, 10), (10, 12), (11, 15)] {
        csv += &format!("{m:02}/18/2026,STREAMFLIX,-{amt}.00\n");
    }
    csv += "12/01/2026,PAYROLL ACME,5000.00\n";
    csv += "11/30/2026,OVERDRAFT FEE,-35.00\n";
    csv += "12/01/2026,CORNER CAFE,-40.00\n12/03/2026,CORNER CAFE,-50.00\n";
    csv += "12/08/2026,CORNER CAFE,-60.00\n12/12/2026,HARDWARE HUT,-90.00\n";
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    a
}

#[test]
fn last_week_against_the_week_before_with_bills_due_and_saving_moves() {
    let a = app();
    a.set_budget("*", 200_000).unwrap();
    let r = a.weekly_recap().unwrap();
    assert_eq!(r.week_of, "2026-12-07");
    assert_eq!((r.spent_cents, r.prior_week_cents), (15_000, 12_500));
    let b = r.budget.unwrap();
    assert_eq!((b.budget_cents, b.month_gone_pct), (200_000, 45));
    assert!(r
        .bills
        .iter()
        .any(|b| b.payee == "STREAMFLIX" && b.day == "2026-12-18"));
    let kinds: Vec<&str> = r.moves.iter().map(|m| m.kind.as_str()).collect();
    assert!(kinds.contains(&"price_rise"), "{kinds:?}");
    assert!(kinds.contains(&"fees"), "{kinds:?}");
    let fee = r.moves.iter().find(|m| m.kind == "fees").unwrap();
    assert_eq!(fee.yearly_cents, 3_500 * 365 / 90);
    assert!(r
        .moves
        .windows(2)
        .all(|w| w[0].yearly_cents >= w[1].yearly_cents));
    assert!(!r.seen);
    a.mark_recap_seen(&r.week_of).unwrap();
    assert!(a.weekly_recap().unwrap().seen);
}

#[test]
fn the_email_notice_is_opt_in_and_goes_once_a_week() {
    let a = app();
    assert_eq!(a.recap_notice_due().unwrap(), None);
    assert!(a.set_recap_notice(true, "not an address").is_err());
    a.set_recap_notice(true, "me@example.com").unwrap();
    let (to, week) = a.recap_notice_due().unwrap().unwrap();
    assert_eq!(
        (to.as_str(), week.as_str()),
        ("me@example.com", "2026-12-07")
    );
    assert!(!a.recap_notice().unwrap().confirmed);
    a.recap_notice_sent(&week).unwrap();
    assert!(a.recap_notice().unwrap().confirmed);
    assert_eq!(a.recap_notice_due().unwrap(), None);
    // Turning it on ends Private mode: the email address leaves this computer.
    assert!(!a.connections().unwrap().private);
    a.set_recap_notice(false, "me@example.com").unwrap();
    let n = a.recap_notice().unwrap();
    assert!(!n.on && !n.confirmed);
    assert!(a.connections().unwrap().private);
}
