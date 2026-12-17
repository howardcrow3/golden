//! Data integrity across screens. Golden must never show figures the person didn't give it as
//! if they were theirs, and the same money must read the same on every screen.
//!
//! 1. An empty database gives zero or empty on every real-data view.
//! 2. Plan screens with nothing entered ask for the plan (or say "example"); no invented wealth.
//! 3. Totals reconcile: net worth = the accounts = the balance sheet; cash flow = the
//!    transactions = the net worth series' flows; the estate's parts add up to its gross.
//! 4. Nothing is counted twice: re-importing a statement changes no total anywhere.
//!
//! empty_screens.rs covers every screen's load commands on an empty database, and the desktop
//! app's noInventedFigures.test.ts renders every screen from those answers and fails on any
//! dollar figure, so a screen's own hard-coded examples are caught too.
use fin_app::household::{HomeRow, Household};
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn today() -> NaiveDate {
    d(2026, 12, 16)
}

fn empty() -> App {
    App::in_memory().unwrap().with_clock(today)
}

const CHECKING: &str = "Date,Description,Amount\n\
10/01/2026,ACME PAYROLL,5000.00\n\
10/03/2026,RENT PAYMENT LANDLORD,-1500.00\n\
10/09/2026,GROCERY MART,-212.40\n\
11/01/2026,ACME PAYROLL,5000.00\n\
11/03/2026,RENT PAYMENT LANDLORD,-1500.00\n\
11/20/2026,PAYMENT TO VISA CARD,-300.00\n\
12/01/2026,ACME PAYROLL,5000.00\n";

const VISA: &str = "Date,Description,Amount\n\
10/15/2026,POS DEBIT STORE,-200.00\n\
11/12/2026,COFFEE HOUSE,-18.50\n\
11/20/2026,PAYMENT THANK YOU,300.00\n";

fn with_data() -> App {
    let mut a = empty();
    a.import_statement(CHECKING.as_bytes(), "Checking", "checking")
        .unwrap();
    a.import_statement(VISA.as_bytes(), "Visa", "credit")
        .unwrap();
    a
}

/// Every money figure the real-data screens show, in one tuple, so a re-import can be compared.
/// Balance sheet assets, debts and net worth, the accounts total, the net worth chart today,
/// the transaction count and each month's income and spending.
type Snapshot = (i64, i64, i64, i64, i64, usize, Vec<(String, i64, i64)>);

fn snapshot(a: &App) -> Snapshot {
    let sheet = a.balance_sheet().unwrap();
    let accounts: i64 = a.accounts().unwrap().iter().map(|r| r.balance_cents).sum();
    let s = a.net_worth_series("month", 0, None, None).unwrap();
    let nw = s.periods.last().map(|p| p.net_worth_cents).unwrap_or(0);
    let txns = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .len();
    let flows = a
        .cash_flow(d(2026, 1, 1), today(), "month")
        .unwrap()
        .into_iter()
        .map(|r| (r.period, r.income_cents, r.spending_cents))
        .collect();
    (
        sheet.assets_cents,
        sheet.debts_cents,
        sheet.net_worth_cents,
        accounts,
        nw,
        txns,
        flows,
    )
}

// ---------------------------------------------------------------- 1. empty database

#[test]
fn an_empty_database_shows_zero_or_nothing_on_every_real_data_view() {
    let a = empty();
    assert!(a.accounts().unwrap().is_empty());
    assert!(a
        .transactions("2000-01-01", "2100-01-01", false)
        .unwrap()
        .is_empty());
    let sheet = a.balance_sheet().unwrap();
    assert_eq!(
        (sheet.assets_cents, sheet.debts_cents, sheet.net_worth_cents),
        (0, 0, 0)
    );
    assert!(sheet
        .assets
        .iter()
        .chain(&sheet.debts)
        .all(|l| l.cents == 0));
    for grain in ["week", "month", "quarter", "year"] {
        let s = a.net_worth_series(grain, 0, None, None).unwrap();
        for p in &s.periods {
            assert_eq!(p.net_worth_cents, 0, "{grain} {}", p.period);
            assert!(p.assets.iter().chain(&p.debts).all(|c| *c == 0));
            assert_eq!((p.income_cents, p.spending_cents), (0, 0));
        }
        assert!(s.accounts.is_empty());
        for r in a.cash_flow(d(2026, 1, 1), today(), grain).unwrap() {
            assert_eq!((r.income_cents, r.spending_cents, r.count), (0, 0, 0));
        }
    }
    let pace = a.spending_pace(today()).unwrap();
    assert_eq!((pace.this_total, pace.last_total), (0, 0));
    assert!(a.recurring("2026-01-01", "2026-12-31").unwrap().is_empty());
    // Goals: no goals and no debts to pay down; nothing stands in for them.
    assert!(a.goals().unwrap().is_empty());
    let p = a.pay_down(None, None).unwrap();
    assert!(p.debts.is_empty() && p.included.is_empty());
    assert_eq!(p.principal_cents, 0);
    assert!(p.ways.iter().all(|w| w.interest_cents == 0));
    // Every other screen's load commands: see empty_screens.rs, and the desktop app's
    // noInventedFigures.test.ts, which renders every screen from them.
}

// ---------------------------------------------------------------- 2. no invented plan figures

#[test]
fn with_nothing_entered_the_plan_holds_no_money() {
    let a = empty();
    let h = a.household().unwrap();
    assert!(!h.has_money(), "{h:?}");
    assert_eq!(h, Household::starter());
    assert!(a.plan_needs_setup().unwrap());
}

#[test]
fn with_nothing_entered_every_plan_screen_says_so() {
    let a = empty();
    let e = a.estate_report(None, today()).unwrap();
    assert!(e.needs_setup);
    assert_eq!(e.report.gross_cents, 0, "no estate from nothing");
    assert_eq!(e.report.net_legacy_cents, 0);

    let s = a.plan_summary().unwrap();
    assert!(s.example);
    assert!(
        !s.sentence.contains('$') && !s.sentence.contains('%'),
        "{}",
        s.sentence
    );

    assert!(a.futures_input(today()).unwrap().example);
    let pva = a.plan_vs_actual().unwrap();
    assert!(pva.example);
    assert_eq!(pva.start_savings_cents, 0);
    let g = a.glide_path(None).unwrap();
    assert!(g.assumed && g.example);
    let t = a.tax_law(None).unwrap();
    assert!(t.assumed && t.example);
    assert!(a.refine_plan().unwrap().example);
}

#[test]
fn saving_a_birth_date_alone_does_not_make_up_a_plan() {
    // Settings > Family saves the household on its own: that must not save invented money.
    let a = empty();
    let mut h = a.household().unwrap();
    h.people[0].birth_date = "1970-03-02".into();
    a.save_household(&h).unwrap();
    assert!(a.household_is_saved().unwrap());
    assert!(!a.household().unwrap().has_money());
    assert!(a.plan_needs_setup().unwrap(), "still no plan to show");
    assert!(a.estate_report(None, today()).unwrap().needs_setup);
    assert!(a.plan_summary().unwrap().example);
}

#[test]
fn money_entered_by_the_person_turns_the_plan_screens_on() {
    let a = empty();
    let mut h = a.household().unwrap();
    h.taxable_cents = 25_000_000;
    h.spending_cents = 4_000_000;
    a.save_household(&h).unwrap();
    assert!(!a.plan_needs_setup().unwrap());
    let e = a.estate_report(None, today()).unwrap();
    assert!(!e.needs_setup);
    assert!(!a.plan_summary().unwrap().example);
    assert!(!a.futures_input(today()).unwrap().example);
}

#[test]
fn real_accounts_do_not_turn_into_plan_money_by_themselves() {
    // Imported accounts show on Net worth; the plan uses them only once the person links them.
    let a = with_data();
    assert!(a.balance_sheet().unwrap().net_worth_cents > 0);
    assert!(!a.household().unwrap().has_money());
    assert!(a.plan_needs_setup().unwrap());
}

// ---------------------------------------------------------------- 3. totals reconcile

#[test]
fn net_worth_is_the_same_on_every_screen() {
    let a = with_data();
    let (assets, debts, net, accounts, series, _, _) = snapshot(&a);
    assert_eq!(assets - debts, net);
    assert_eq!(net, series, "Net worth chart's today = balance sheet");
    assert_eq!(accounts, net, "accounts list adds up to net worth");
    // Checking: 15,000 - 3,000 - 212.40 - 300 = 11,487.60; the Visa was paid 300 against
    // 218.50 of purchases, so it holds an 81.50 credit.
    assert_eq!(net, 1_148_760 + 8_150);
}

#[test]
fn cash_flow_matches_the_net_worth_series_flows_month_by_month() {
    let a = with_data();
    let flows = a.cash_flow(d(2026, 10, 1), today(), "month").unwrap();
    let s = a.net_worth_series("month", 3, None, None).unwrap();
    for p in &s.periods {
        let f = flows.iter().find(|r| r.period == p.period).unwrap();
        assert_eq!(f.income_cents, p.income_cents, "{}", p.period);
        assert_eq!(f.spending_cents, p.spending_cents, "{}", p.period);
    }
    let income: i64 = flows.iter().map(|r| r.income_cents).sum();
    let spending: i64 = flows.iter().map(|r| r.spending_cents).sum();
    assert_eq!(
        income, 1_500_000,
        "three paychecks, no card payment as income"
    );
    // Rent twice, groceries, store, coffee; the 300 card payment is a transfer, not spending.
    assert_eq!(spending, 300_000 + 21_240 + 20_000 + 1_850);
}

#[test]
fn the_estate_adds_up_and_starts_from_the_plan() {
    let a = empty();
    let mut h = Household::sample();
    h.home = Some(HomeRow {
        value_cents: 50_000_000,
        basis_cents: 20_000_000,
        mortgage_balance_cents: 0,
        mortgage_rate_bp: 0,
        mortgage_years_left: 0,
        sell_year: None,
        selling_cost_bp: 600,
        replacement_cost_cents: 0,
        rent_after_cents: 0,
    });
    a.save_household(&h).unwrap();
    let v = a.estate_report(Some(v_first(&a)), today()).unwrap();
    let r = &v.report;
    let parts: i64 = r.assets.iter().sum();
    assert_eq!(
        parts, r.gross_cents,
        "gross = what each kind of asset holds"
    );
    let links: i64 = r.links.iter().map(|l| l.cents).sum();
    assert_eq!(links, r.gross_cents, "every dollar goes somewhere");
    assert_eq!(r.drag_cents + r.net_legacy_cents, r.gross_cents);
    // In the first year the estate is about what the plan holds today: the accounts and the
    // home, within a year of saving and growth. Never millions more.
    let today_total =
        h.cash_cents + h.taxable_cents + h.traditional_cents + h.roth_cents + 50_000_000;
    assert!(
        (r.gross_cents - today_total).abs() < today_total / 3,
        "first-year estate {} vs today {}",
        r.gross_cents,
        today_total
    );
}

fn v_first(a: &App) -> i32 {
    a.estate_report(None, today()).unwrap().first_year
}

// ---------------------------------------------------------------- 4. nothing counted twice

#[test]
fn importing_the_same_statements_again_changes_nothing_anywhere() {
    let mut a = with_data();
    let before = snapshot(&a);
    a.import_statement(CHECKING.as_bytes(), "Checking", "checking")
        .unwrap();
    a.import_statement(VISA.as_bytes(), "Visa", "credit")
        .unwrap();
    assert_eq!(snapshot(&a), before);
}
