use fin_app::App;
use fin_core::NaiveDate;

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}
fn app() -> App {
    App::in_memory().unwrap().with_clock(|| d(11, 16))
}
fn month(a: &App) -> fin_app::PeriodRow {
    a.cash_flow(d(11, 1), d(11, 30), "month").unwrap().remove(0)
}

#[test]
fn a_full_refund_cancels_the_purchase_in_the_totals() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n11/01/2026,ACME PAYROLL,3000.00\n11/03/2026,TARGET #1234,-80.00\n11/10/2026,TARGET RETURN,80.00\n11/11/2026,SHELL OIL,-40.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    // Income is the pay only and spending only the fuel: the return is not income.
    assert_eq!((m.income_cents, m.spending_cents), (300_000, 4_000));
    // The money is still counted in the balance, and both lines are still listed.
    assert_eq!(a.balance_sheet().unwrap().net_worth_cents, 300_000 - 4_000);
    let rows = a.transactions("2026-11-01", "2026-11-30", false).unwrap();
    assert_eq!(rows.len(), 4);
    // The purchase and its return are marked so the list can say why neither counts.
    let refunded: Vec<&str> = rows
        .iter()
        .filter(|r| r.refunded)
        .map(|r| r.payee.as_str())
        .collect();
    assert_eq!(refunded.len(), 2);
    assert!(refunded.iter().all(|p| p.starts_with("TARGET")));
}

#[test]
fn a_partial_refund_lowers_spending_and_one_from_another_shop_stays_income() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n11/03/2026,TARGET #1234,-80.00\n11/10/2026,TARGET RETURN,35.00\n11/12/2026,WALMART REFUND,80.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    // The $35 back from Target lowers its $80 to $45 of spending; Walmart's $80, with no
    // purchase to match, stays money in.
    assert_eq!((m.income_cents, m.spending_cents), (8_000, 4_500));
}

#[test]
fn each_purchase_is_cancelled_once() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n11/03/2026,TARGET,-20.00\n11/05/2026,TARGET,-20.00\n11/10/2026,TARGET RETURN,20.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    // One purchase is cancelled by the one refund; the other still counts.
    assert_eq!((m.income_cents, m.spending_cents), (0, 2_000));
}

#[test]
fn a_refund_long_after_the_purchase_is_not_paired() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n01/03/2026,TARGET,-20.00\n11/10/2026,TARGET RETURN,20.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert_eq!(month(&a).income_cents, 2_000);
}

#[test]
fn a_purchase_already_cancelled_by_a_refund_is_not_also_a_transfer() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n11/03/2026,BEST BUY 0042,-50.00\n11/10/2026,BEST BUY RETURN,50.00\n",
        "Card",
        "credit",
    )
    .unwrap();
    // Money a friend sends the next day, into another account, for the same amount.
    a.import_statement(
        b"Date,Description,Amount\n11/04/2026,ZELLE FROM BOB,50.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    // Bob's money is income; the purchase and its return cancel out.
    assert_eq!((m.income_cents, m.spending_cents), (5_000, 0));
}

#[test]
fn a_paycheck_is_never_taken_for_a_refund() {
    let mut a = app();
    // An invoice paid to the employer, then that employer's payroll for the same amount.
    a.import_statement(
        b"Date,Description,Amount\n11/01/2026,ACME CORP INVOICE,-2500.00\n11/15/2026,ACME PAYROLL,2500.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    assert_eq!((m.income_cents, m.spending_cents), (250_000, 250_000));
}

#[test]
fn money_from_one_person_does_not_cancel_money_sent_to_another() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n11/02/2026,ZELLE TO JOHN SMITH,-50.00\n11/09/2026,ZELLE FROM MARY JONES,50.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    assert_eq!((m.income_cents, m.spending_cents), (5_000, 5_000));
}

#[test]
fn a_statement_replacing_a_refunded_bank_purchase_keeps_the_pair() {
    use fin_core::Money;
    use fin_db::bank::BankTxn;
    let mut db = fin_db::Db::open_in_memory().unwrap();
    let acct = db.add_account("Checking", "checking", None, None).unwrap();
    let bank = |id: &str, day: NaiveDate, cents: i64| BankTxn {
        external_id: id.into(),
        account: acct,
        day,
        amount: Money::from_cents(cents),
        payee: "TARGET #12".into(),
        memo: String::new(),
        pending: false,
        replaces: None,
        category: None,
        item: String::new(),
    };
    db.apply_bank_changes(
        &[bank("b1", d(11, 3), -5000), bank("b2", d(11, 10), 5000)],
        &[],
    )
    .unwrap();
    let mut a = App::new(db).with_clock(|| d(11, 20));
    a.mark_refunds().unwrap();
    assert_eq!(month(&a).spending_cents, 0);
    // The statement has the purchase (and a coffee) but was printed before the refund.
    a.import_statement(
        b"Date,Description,Amount\n11/03/2026,TARGET #12,-50.00\n11/07/2026,SHELL,-1.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let m = month(&a);
    assert_eq!((m.income_cents, m.spending_cents), (0, 100));
}
