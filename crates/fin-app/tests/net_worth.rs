//! The Net worth screen's series: balances by kind, income and spending per period, filters.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn app() -> App {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    app.import_statement(
        "Date,Description,Amount\n09/01/2026,ACME PAYROLL,5000.00\n09/03/2026,RENT PAYMENT LANDLORD,-1500.00\n10/01/2026,ACME PAYROLL,5000.00\n10/03/2026,RENT PAYMENT LANDLORD,-1500.00\n11/01/2026,ACME PAYROLL,5000.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    app.import_statement(
        "Date,Description,Amount\n10/15/2026,POS DEBIT STORE,-200.00\n".as_bytes(),
        "Visa",
        "credit",
    )
    .unwrap();
    app
}

#[test]
fn months_carry_balances_by_kind_and_the_months_flows() {
    let a = app();
    let s = a.net_worth_series("month", 3, None, None).unwrap();
    let p: Vec<_> = s.periods.iter().map(|p| p.period.as_str()).collect();
    assert_eq!(p, ["2026-09", "2026-10", "2026-11"]);
    let oct = &s.periods[1];
    assert_eq!(oct.end, "2026-10-31");
    assert_eq!(oct.assets[0], 700_000);
    assert_eq!(oct.debts[0], 20_000);
    assert_eq!(oct.net_worth_cents, 680_000);
    assert_eq!(oct.change_cents, 680_000 - 350_000);
    assert_eq!(oct.income_cents, 500_000);
    assert_eq!(oct.spending_cents, 170_000);
    // The current period is as of today and matches the balance sheet.
    let now = s.periods.last().unwrap();
    assert_eq!(now.end, "2026-11-16");
    assert_eq!(
        now.net_worth_cents,
        a.balance_sheet().unwrap().net_worth_cents
    );
    assert_eq!(s.asset_classes.len(), s.periods[0].assets.len());
    assert_eq!(s.debt_classes.len(), s.periods[0].debts.len());
}

#[test]
fn change_is_income_less_spending_when_nothing_else_moves() {
    let s = app().net_worth_series("month", 3, None, None).unwrap();
    for p in &s.periods {
        assert_eq!(
            p.change_cents,
            p.income_cents - p.spending_cents,
            "{}",
            p.period
        );
    }
}

#[test]
fn every_grain_works_and_zero_means_since_the_first_line() {
    let a = app();
    for g in ["week", "month", "quarter", "year"] {
        let s = a.net_worth_series(g, 0, None, None).unwrap();
        assert!(s.periods.len() >= 2, "{g}");
        assert_eq!(s.periods.last().unwrap().net_worth_cents, 1_180_000, "{g}");
    }
    let q = a.net_worth_series("quarter", 0, None, None).unwrap();
    let names: Vec<_> = q.periods.iter().map(|p| p.period.as_str()).collect();
    assert_eq!(names, ["2026-Q3", "2026-Q4"]);
    assert_eq!(q.first_day.as_deref(), Some("2026-09-01"));
    assert!(a.net_worth_series("decade", 3, None, None).is_err());
    assert!(a.net_worth_series("week", 261, None, None).is_err());
}

#[test]
fn transfers_between_your_accounts_are_not_income_or_spending() {
    let mut a = app();
    a.import_statement(
        "Date,Description,Amount\n11/05/2026,TRANSFER TO SAVINGS,-1000.00\n".as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    a.import_statement(
        "Date,Description,Amount\n11/05/2026,TRANSFER FROM CHECKING,1000.00\n".as_bytes(),
        "Savings",
        "savings",
    )
    .unwrap();
    let s = a.net_worth_series("month", 1, None, None).unwrap();
    let nov = &s.periods[0];
    assert_eq!(nov.income_cents, 500_000);
    assert_eq!(nov.spending_cents, 0);
    assert_eq!(nov.net_worth_cents, 1_180_000);
}

#[test]
fn owners_split_the_household_and_add_up() {
    let a = app();
    let mut h = a.household().unwrap();
    let mut ben = h.people[0].clone();
    ben.id = String::new();
    ben.name = "Ben".into();
    h.people.push(ben);
    a.save_household(&h).unwrap();
    let h = a.household().unwrap();
    let ana = h.people[0].id.clone();
    let visa = a
        .accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "Visa")
        .unwrap()
        .id;
    a.set_account_owner(visa, &ana).unwrap();
    let all = a.net_worth_series("month", 2, None, None).unwrap();
    let mine = a.net_worth_series("month", 2, Some(&ana), None).unwrap();
    let joint = a.net_worth_series("month", 2, Some("joint"), None).unwrap();
    let ben = a
        .net_worth_series("month", 2, Some(&h.people[1].id), None)
        .unwrap();
    assert_eq!(all.owners.len(), 3);
    for i in 0..2 {
        let sum = mine.periods[i].net_worth_cents
            + joint.periods[i].net_worth_cents
            + ben.periods[i].net_worth_cents;
        assert_eq!(sum, all.periods[i].net_worth_cents);
        let spent = mine.periods[i].spending_cents
            + joint.periods[i].spending_cents
            + ben.periods[i].spending_cents;
        assert_eq!(spent, all.periods[i].spending_cents);
    }
    assert_eq!(mine.periods[0].debts[0], 20_000);
    assert_eq!(ben.periods[1].net_worth_cents, 0);
}

#[test]
fn sides_split_the_household_when_business_is_on() {
    let a = app();
    let visa = a
        .accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "Visa")
        .unwrap()
        .id;
    // Off: the side is ignored.
    let off = a
        .net_worth_series("month", 2, None, Some("business"))
        .unwrap();
    assert!(!off.business);
    assert_eq!(off.periods[1].net_worth_cents, 1_180_000);
    a.set_business_enabled(true).unwrap();
    a.set_account_side(visa, "business").unwrap();
    let all = a.net_worth_series("month", 2, None, None).unwrap();
    let biz = a
        .net_worth_series("month", 2, None, Some("business"))
        .unwrap();
    let personal = a
        .net_worth_series("month", 2, None, Some("personal"))
        .unwrap();
    assert!(biz.business);
    assert_eq!(biz.periods[0].debts[0], 20_000);
    assert_eq!(biz.periods[0].spending_cents, 20_000);
    for i in 0..2 {
        assert_eq!(
            biz.periods[i].net_worth_cents + personal.periods[i].net_worth_cents,
            all.periods[i].net_worth_cents
        );
        assert_eq!(
            biz.periods[i].spending_cents + personal.periods[i].spending_cents,
            all.periods[i].spending_cents
        );
    }
    assert!(a.net_worth_series("month", 2, None, Some("hobby")).is_err());
}

#[test]
fn starting_balances_and_holdings_count_by_kind() {
    let a = app();
    a.add_holding("Our house", "Property", 50_000_000).unwrap();
    a.add_holding("Civic", "Vehicle", 1_500_000).unwrap();
    let s = a.net_worth_series("year", 1, None, None).unwrap();
    let y = &s.periods[0];
    assert_eq!(y.assets[4], 50_000_000);
    assert_eq!(y.assets[5], 1_500_000);
    assert_eq!(
        y.net_worth_cents,
        a.balance_sheet().unwrap().net_worth_cents
    );
}

#[test]
fn each_account_has_a_balance_per_period_that_adds_up() {
    let a = app();
    let s = a.net_worth_series("month", 3, None, None).unwrap();
    assert_eq!(s.accounts.len(), 2);
    assert_eq!(s.accounts[0].name, "Checking");
    let visa = &s.accounts[1];
    assert!(visa.owed);
    assert_eq!(visa.values, vec![0, -20_000, -20_000]);
    for (i, p) in s.periods.iter().enumerate() {
        let sum: i64 = s.accounts.iter().map(|r| r.values[i]).sum();
        assert_eq!(sum, p.net_worth_cents);
    }
}
