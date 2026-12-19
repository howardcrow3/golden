use fin_app::App;

fn csv(lines: &[(&str, &str, &str)]) -> String {
    let mut s = String::from("Date,Description,Amount\n");
    for (d, p, a) in lines {
        s += &format!("{d},{p},{a}\n");
    }
    s
}

fn app(lines: &[(&str, &str, &str)]) -> App {
    let mut app = App::in_memory().unwrap();
    app.import_statement(csv(lines).as_bytes(), "Checking", "checking")
        .unwrap();
    app
}

const ALL: (&str, &str) = ("2026-01-01", "2026-12-31");

fn monthly(payee: &str, amount: &str, months: &[u32], day: u32) -> Vec<(String, String, String)> {
    months
        .iter()
        .map(|m| {
            (
                format!("{m:02}/{day:02}/2026"),
                payee.to_string(),
                amount.to_string(),
            )
        })
        .collect()
}

fn build(parts: Vec<Vec<(String, String, String)>>) -> App {
    let flat: Vec<(String, String, String)> = parts.into_iter().flatten().collect();
    let refs: Vec<(&str, &str, &str)> = flat
        .iter()
        .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
        .collect();
    app(&refs)
}

#[test]
fn finds_a_monthly_subscription_and_its_yearly_cost() {
    let a = build(vec![monthly(
        "NETFLIX.COM 8005551212",
        "-15.49",
        &[1, 2, 3, 4, 5, 6],
        14,
    )]);
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].cadence, "monthly");
    assert_eq!(r[0].typical_cents, -1549);
    assert_eq!(r[0].times_seen, 6);
    assert_eq!(r[0].yearly_cents, -1549 * 12);
    assert_eq!(r[0].last_seen, "2026-06-14");
    assert_eq!(r[0].next_expected, "2026-07-14");
}

#[test]
fn paychecks_are_recurring_income() {
    let a = build(vec![
        monthly("ACME PAYROLL", "5000.00", &[1, 2, 3, 4], 1),
        monthly("ACME PAYROLL", "5000.00", &[1, 2, 3, 4], 15),
    ]);
    // Two paydays a month look like a 15-day rhythm: every two weeks is the nearest.
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    assert_eq!(r.len(), 1);
    assert!(r[0].typical_cents == 500_000 && r[0].yearly_cents > 0);
}

#[test]
fn store_numbers_do_not_split_a_payee() {
    let a = build(vec![
        monthly("SPOTIFY USA 1234", "-10.99", &[1, 2], 5),
        monthly("SPOTIFY USA 9876", "-10.99", &[3, 4], 5),
    ]);
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].times_seen, 4);
}

#[test]
fn irregular_shopping_is_not_recurring() {
    let a = build(vec![vec![
        ("01/03/2026".into(), "TRADER JOES".into(), "-60.00".into()),
        ("01/05/2026".into(), "TRADER JOES".into(), "-45.00".into()),
        ("01/19/2026".into(), "TRADER JOES".into(), "-80.00".into()),
        ("02/22/2026".into(), "TRADER JOES".into(), "-52.00".into()),
    ]]);
    assert!(a.recurring(ALL.0, ALL.1).unwrap().is_empty());
}

#[test]
fn two_sightings_are_not_enough() {
    let a = build(vec![monthly("GYM", "-30.00", &[1, 2], 3)]);
    assert!(a.recurring(ALL.0, ALL.1).unwrap().is_empty());
}

#[test]
fn a_steady_rhythm_with_wildly_different_amounts_is_not_recurring() {
    let a = build(vec![vec![
        ("01/10/2026".into(), "MYSTERY CO".into(), "-10.00".into()),
        ("02/10/2026".into(), "MYSTERY CO".into(), "-500.00".into()),
        ("03/10/2026".into(), "MYSTERY CO".into(), "-3.00".into()),
        ("04/10/2026".into(), "MYSTERY CO".into(), "-900.00".into()),
    ]]);
    assert!(a.recurring(ALL.0, ALL.1).unwrap().is_empty());
}

#[test]
fn drifting_utility_bills_still_count_and_one_skipped_month_is_forgiven() {
    let a = build(vec![vec![
        ("01/12/2026".into(), "CITY POWER".into(), "-110.00".into()),
        ("02/12/2026".into(), "CITY POWER".into(), "-125.00".into()),
        ("03/12/2026".into(), "CITY POWER".into(), "-118.00".into()),
        ("05/12/2026".into(), "CITY POWER".into(), "-121.00".into()),
        ("06/12/2026".into(), "CITY POWER".into(), "-115.00".into()),
    ]]);
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].cadence, "monthly");
}

#[test]
fn biggest_yearly_amount_first_and_empty_ledger_is_empty() {
    let a = build(vec![
        monthly("GYM", "-30.00", &[1, 2, 3, 4], 3),
        monthly("RENT PAYMENT LANDLORD", "-1500.00", &[1, 2, 3, 4], 1),
    ]);
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    assert_eq!(r.len(), 2);
    assert!(r[0].payee.contains("RENT"));
    assert!(App::in_memory()
        .unwrap()
        .recurring(ALL.0, ALL.1)
        .unwrap()
        .is_empty());
}

#[test]
fn bad_dates_are_readable_errors() {
    assert!(App::in_memory().unwrap().recurring("nope", ALL.1).is_err());
}

#[test]
fn a_card_payment_paired_with_the_card_is_not_a_bill() {
    // Paying the card each month is not another bill on top of what was bought on it.
    let mut a = build(vec![
        monthly("CHASE CARD AUTOPAY", "-400.00", &[1, 2, 3, 4], 15),
        monthly("NETFLIX.COM", "-15.49", &[1, 2, 3, 4], 14),
    ]);
    let card: String = [1, 2, 3, 4]
        .iter()
        .map(|m| format!("{m:02}/16/2026,AUTOMATIC PAYMENT - THANK YOU,400.00\n"))
        .collect();
    a.import_statement(
        format!("Date,Description,Amount\n{card}").as_bytes(),
        "Visa card",
        "credit",
    )
    .unwrap();
    let r = a.recurring(ALL.0, ALL.1).unwrap();
    let payees: Vec<&str> = r.iter().map(|x| x.payee.as_str()).collect();
    assert_eq!(payees, vec!["NETFLIX.COM"]);
}

fn biweekly(payee: &str, amount: &str) -> String {
    let mut s = String::from("Date,Description,Amount\n");
    let mut d = chrono::NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
    for _ in 0..10 {
        s += &format!("{},{payee},{amount}\n", d.format("%m/%d/%Y"));
        d += chrono::Duration::days(14);
    }
    s
}

#[test]
fn money_landing_in_a_401k_is_not_pay() {
    let mut app = App::in_memory().unwrap();
    app.import_statement(
        biweekly("ACME PAYROLL", "2100.00").as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    app.import_statement(
        biweekly("Participant Cur Yr", "323.00").as_bytes(),
        "Fidelity 401k",
        "retirement",
    )
    .unwrap();
    let r = app.recurring(ALL.0, ALL.1).unwrap();
    let pay: Vec<_> = r
        .iter()
        .filter(|x| x.is_pay())
        .map(|x| x.payee.as_str())
        .collect();
    assert_eq!(pay, ["ACME PAYROLL"]);
    let k = r.iter().find(|x| x.payee == "Participant Cur Yr").unwrap();
    assert_eq!(
        (k.account.as_str(), k.account_kind.as_str()),
        ("Fidelity 401k", "retirement")
    );
}

#[test]
fn a_deposit_can_be_marked_not_pay_and_back() {
    let mut app = App::in_memory().unwrap();
    app.import_statement(
        biweekly("VENMO CASHOUT", "50.00").as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    let pay = |app: &App| {
        app.recurring(ALL.0, ALL.1)
            .unwrap()
            .iter()
            .any(|x| x.is_pay())
    };
    assert!(pay(&app));
    app.set_not_pay("VENMO CASHOUT 1234", true).unwrap();
    assert!(!pay(&app));
    // Still listed as regular money in, only not as a paycheck.
    assert_eq!(app.recurring(ALL.0, ALL.1).unwrap().len(), 1);
    app.set_not_pay("VENMO CASHOUT", false).unwrap();
    assert!(pay(&app));
}

#[test]
fn recurring_lines_show_each_line_and_its_statement() {
    let mut app = App::in_memory().unwrap();
    app.import_statement(
        biweekly("Participant Cur Yr", "323.00").as_bytes(),
        "Fidelity 401k",
        "retirement",
    )
    .unwrap();
    app.vault_add(
        "Fidelity 401k statement 2026.txt",
        b"Fidelity 401(k) Plan statement 2026\nParticipant Cur Yr 323.00\n",
    )
    .unwrap();
    let lines = app
        .recurring_lines("Participant Cur Yr", true, ALL.0, ALL.1)
        .unwrap();
    assert_eq!(lines.len(), 10);
    let first = &lines[0];
    assert_eq!(first.day, "2026-01-02");
    assert_eq!(first.account, "Fidelity 401k");
    assert_eq!(first.account_kind, "retirement");
    assert_eq!(first.payee, "Participant Cur Yr");
    assert_eq!(first.cents, 32_300);
    assert_eq!(
        first.statement.as_ref().unwrap().name,
        "Fidelity 401k statement 2026.txt"
    );
    // Money out under the same name is a different item.
    assert!(app
        .recurring_lines("Participant Cur Yr", false, ALL.0, ALL.1)
        .unwrap()
        .is_empty());
}
