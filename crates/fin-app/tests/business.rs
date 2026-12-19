//! The optional personal and business split: off by default, and when on, Personal plus
//! Business equals the household total, to the cent.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}
fn today() -> NaiveDate {
    d(2026, 11, 28)
}

fn totals(app: &App, side: Option<&str>) -> (i64, i64) {
    let rows = app
        .side_cash_flow(d(2026, 11, 1), today(), "month", side)
        .unwrap();
    (
        rows.iter().map(|r| r.income_cents).sum(),
        rows.iter().map(|r| r.spending_cents).sum(),
    )
}

fn spending_by_category(app: &App, side: Option<&str>) -> i64 {
    app.side_categories(d(2026, 11, 10), "month", false, side)
        .unwrap()
        .iter()
        .map(|c| c.cents)
        .sum()
}

/// Personal checking with pay and a mixed shop, and a business card with software.
fn household() -> App {
    let mut app = App::in_memory().unwrap().with_clock(today);
    let home = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,4000.00\n\
        11/04/2026,COSTCO WHOLESALE,-210.00\n\
        11/06/2026,CLIENT INVOICE 1042,1500.00\n";
    let card = "Date,Description,Amount\n\
        11/05/2026,ADOBE CREATIVE CLOUD,-59.99\n\
        11/09/2026,AWS,-12.40\n";
    app.import_statement(home.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(card.as_bytes(), "Biz card", "credit")
        .unwrap();
    app
}

fn account_id(app: &App, name: &str) -> i64 {
    app.accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == name)
        .unwrap()
        .id
}

fn line_id(app: &App, payee: &str) -> i64 {
    app.all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.payee.contains(payee))
        .unwrap()
        .id
}

fn assert_sides_add_up(app: &App) {
    let all = totals(app, None);
    let p = totals(app, Some("personal"));
    let b = totals(app, Some("business"));
    assert_eq!((p.0 + b.0, p.1 + b.1), all, "{p:?} + {b:?}");
    assert_eq!(
        spending_by_category(app, Some("personal")) + spending_by_category(app, Some("business")),
        spending_by_category(app, None)
    );
}

#[test]
fn the_switch_is_off_by_default_and_a_side_changes_nothing_until_it_is_on() {
    let app = household();
    assert!(!app.business_enabled());
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    // Switch off: every side filter shows the whole household, as before.
    assert_eq!(totals(&app, Some("business")), totals(&app, None));
    assert_eq!(totals(&app, None), {
        let rows = app.cash_flow(d(2026, 11, 1), today(), "month").unwrap();
        (rows[0].income_cents, rows[0].spending_cents)
    });
}

#[test]
fn a_business_account_and_a_moved_line_count_on_the_business_side() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    assert!(app.business_enabled());
    let card = account_id(&app, "Biz card");
    app.set_account_side(card, "business").unwrap();
    let side = |name: &str| {
        app.accounts()
            .unwrap()
            .into_iter()
            .find(|a| a.name == name)
            .unwrap()
            .side
    };
    assert_eq!(side("Biz card"), "business");
    assert_eq!(side("Checking"), "personal");
    assert_eq!(totals(&app, Some("business")), (0, 5_999 + 1_240));
    assert_sides_add_up(&app);
    // The client's payment landed in personal checking; it is business income.
    app.set_txn_side(line_id(&app, "CLIENT INVOICE"), "business")
        .unwrap();
    assert_eq!(totals(&app, Some("business")), (150_000, 7_239));
    assert_eq!(totals(&app, Some("personal")), (400_000, 21_000));
    assert_sides_add_up(&app);
    // Back to following its account.
    app.set_txn_side(line_id(&app, "CLIENT INVOICE"), "")
        .unwrap();
    assert_eq!(totals(&app, Some("business")).0, 0);
}

#[test]
fn turning_the_switch_off_keeps_the_sides_for_later() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    app.set_business_enabled(false).unwrap();
    assert_eq!(totals(&app, Some("business")), totals(&app, None));
    app.set_business_enabled(true).unwrap();
    assert_eq!(totals(&app, Some("business")), (0, 7_239));
}

#[test]
fn a_card_payment_from_personal_to_the_business_card_counts_on_neither_side() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    let before = (
        totals(&app, Some("personal")),
        totals(&app, Some("business")),
    );
    let pay = "Date,Description,Amount\n11/20/2026,PAYMENT TO BIZ CARD,-72.39\n";
    let credit = "Date,Description,Amount\n11/20/2026,PAYMENT THANK YOU,72.39\n";
    app.import_statement(pay.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(credit.as_bytes(), "Biz card", "credit")
        .unwrap();
    assert_eq!(
        (
            totals(&app, Some("personal")),
            totals(&app, Some("business"))
        ),
        before
    );
    assert_sides_add_up(&app);
}

#[test]
fn bad_sides_and_unknown_ids_are_refused() {
    let app = household();
    assert!(app
        .set_account_side(account_id(&app, "Checking"), "both")
        .is_err());
    assert!(app.set_account_side(999_999, "business").is_err());
    assert!(app.set_txn_side(999_999, "business").is_err());
    assert!(app
        .side_cash_flow(d(2026, 11, 1), today(), "month", Some("hobby"))
        .is_err());
}

#[test]
fn the_transaction_list_shows_each_line_side_and_whether_it_was_moved_by_hand() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    app.set_txn_side(line_id(&app, "CLIENT INVOICE"), "business")
        .unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let get = |p: &str| rows.iter().find(|t| t.payee.contains(p)).unwrap();
    assert_eq!(
        (get("ADOBE").side.as_str(), get("ADOBE").side_by_hand),
        ("business", false)
    );
    assert_eq!(
        (get("CLIENT").side.as_str(), get("CLIENT").side_by_hand),
        ("business", true)
    );
    assert_eq!(
        (get("COSTCO").side.as_str(), get("COSTCO").side_by_hand),
        ("personal", false)
    );
    // The list split by side adds up to the cash flow of each side.
    let sum = |side: &str| -> i64 {
        rows.iter()
            .filter(|t| t.side == side && t.amount_cents < 0)
            .map(|t| -t.amount_cents)
            .sum()
    };
    assert_eq!(sum("business"), totals(&app, Some("business")).1);
    assert_eq!(sum("personal"), totals(&app, Some("personal")).1);
}

#[test]
fn a_line_in_a_closed_month_cannot_change_side() {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 12, 15));
    app.import_statement(
        b"Date,Description,Amount\n11/04/2026,COSTCO WHOLESALE,-210.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    app.close_month("2026-11").unwrap();
    let err = app
        .set_txn_side(line_id(&app, "COSTCO"), "business")
        .unwrap_err();
    assert!(err.contains("closed"), "{err}");
}

#[test]
fn remembering_a_merchant_moves_its_other_lines_and_future_imports() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.import_statement(
        b"Date,Description,Amount\n11/12/2026,ZOOM.US 888-799,-15.99\n11/13/2026,ZOOM.US 888-799,-15.99\n11/14/2026,SHELL OIL,-40.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let zooms: Vec<i64> = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .filter(|t| t.payee.starts_with("ZOOM"))
        .map(|t| t.id)
        .collect();
    assert_eq!(zooms.len(), 2);
    // Keep one of them personal by hand first: a remembered rule never overrides that.
    app.set_txn_side(zooms[1], "personal").unwrap();
    let also = app.move_txn_side(zooms[0], "business", true).unwrap();
    assert_eq!(also, 0, "the other one was set by hand");
    assert_eq!(app.side_rules().len(), 1);
    // A new month's statement files Zoom as Business on import.
    app.import_statement(
        b"Date,Description,Amount\n11/20/2026,ZOOM.US 888-799 CA,-15.99\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let new = rows.iter().find(|t| t.day == "2026-11-20").unwrap();
    assert_eq!(new.side, "business");
    assert_eq!(totals(&app, Some("business")).1, 1_599 * 2);
    assert_sides_add_up(&app);
    // Forgetting it (back to "as its account") stops it for future lines.
    app.move_txn_side(zooms[0], "", true).unwrap();
    assert!(app.side_rules().is_empty());
}

#[test]
fn a_remembered_business_merchant_in_a_business_account_changes_nothing() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    let also = app
        .move_txn_side(line_id(&app, "AWS"), "business", true)
        .unwrap();
    assert_eq!(also, 0);
    assert_sides_add_up(&app);
}

#[test]
fn suggestions_offer_business_looking_lines_and_go_away_once_answered() {
    let mut app = household();
    // Off: nothing is suggested.
    assert!(app.side_suggestions().unwrap().is_empty());
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    app.import_statement(
        b"Date,Description,Amount\n11/15/2026,ADOBE CREATIVE CLOUD,-59.99\n11/16/2026,STAPLES 0042,-31.20\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let staples = line_id(&app, "STAPLES");
    // Filed while the switch was off (as an import or rule would), so it stays a suggestion;
    // filing it by hand with the switch on moves it to Business straight away.
    app.set_business_enabled(false).unwrap();
    app.set_category(staples, "Office supplies", false).unwrap();
    app.set_business_enabled(true).unwrap();
    let got = app.side_suggestions().unwrap();
    let payees: Vec<&str> = got.iter().map(|s| s.payee.as_str()).collect();
    assert!(payees.contains(&"ADOBE CREATIVE CLOUD"), "{payees:?}");
    assert!(payees.contains(&"STAPLES 0042"), "{payees:?}");
    assert!(!payees.iter().any(|p| p.contains("COSTCO")));
    let adobe = got.iter().find(|s| s.payee.starts_with("ADOBE")).unwrap();
    assert!(adobe.reason.contains("filed this merchant as Business"));
    // Until answered they count as Personal.
    let personal_before = totals(&app, Some("personal")).1;
    assert!(personal_before >= 5_999 + 3_120);
    app.set_txn_side(adobe.id, "business").unwrap();
    app.set_txn_side(staples, "personal").unwrap();
    assert!(app.side_suggestions().unwrap().is_empty());
    assert_eq!(totals(&app, Some("personal")).1, personal_before - 5_999);
    assert_sides_add_up(&app);
}

#[test]
fn money_back_for_a_business_purchase_lowers_business_spending() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.import_statement(
        b"Date,Description,Amount\n11/18/2026,BEST BUY 00123,-400.00\n11/22/2026,BEST BUY 00123,100.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let buy = rows
        .iter()
        .find(|t| t.payee.starts_with("BEST BUY") && t.amount_cents < 0)
        .unwrap();
    let back = rows
        .iter()
        .find(|t| t.payee.starts_with("BEST BUY") && t.amount_cents > 0)
        .unwrap();
    assert!(back.partial_refund);
    app.set_txn_side(buy.id, "business").unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    assert_eq!(
        rows.iter().find(|t| t.id == back.id).unwrap().side,
        "business"
    );
    // $400 less the $100 back: $300 of business spending, and none of it on the personal side.
    assert_eq!(totals(&app, Some("business")).1, 30_000);
    assert_sides_add_up(&app);
}

fn part(c: &str, cents: i64, side: Option<&str>) -> fin_app::transactions::SplitPart {
    fin_app::transactions::SplitPart {
        category: c.into(),
        cents,
        side: side.map(String::from),
    }
}

#[test]
fn a_split_part_can_sit_on_its_own_side() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    let costco = line_id(&app, "COSTCO");
    // $210 at Costco: $160 of groceries and $50 of office supplies for the business.
    app.set_splits(
        costco,
        vec![
            part("Groceries", -16_000, None),
            part("Office supplies", -5_000, Some("business")),
        ],
    )
    .unwrap();
    assert_eq!(totals(&app, Some("business")).1, 5_000);
    assert_sides_add_up(&app);
    let row = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.id == costco)
        .unwrap();
    assert_eq!(row.splits[1].side.as_deref(), Some("business"));
    assert_eq!(row.splits[0].side, None);
    // A bad side is refused.
    assert!(app
        .set_splits(
            costco,
            vec![part("A", -10_000, Some("hobby")), part("B", -11_000, None)]
        )
        .is_err());
}

#[test]
fn a_remembered_percentage_split_splits_every_new_phone_bill() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.import_statement(
        b"Date,Description,Amount\n11/08/2026,VERIZON WIRELESS,-89.99\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let phone = line_id(&app, "VERIZON");
    let also = app
        .save_split(
            phone,
            vec![
                part("Phone", -5_399, Some("business")),
                part("Phone", -3_600, None),
            ],
            true,
        )
        .unwrap();
    assert_eq!(also, 0);
    assert_eq!(app.split_rules().len(), 1);
    // December's bill is a different amount; it is split 60/40 on import, to the cent.
    app.import_statement(
        b"Date,Description,Amount\n11/27/2026,VERIZON WIRELESS,-91.37\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let next = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.day == "2026-11-27")
        .unwrap();
    assert_eq!(next.splits.len(), 2);
    assert_eq!(next.splits.iter().map(|p| p.cents).sum::<i64>(), -9_137);
    assert_eq!(next.splits[0].cents, -5_482);
    assert_eq!(next.splits[0].side.as_deref(), Some("business"));
    assert_eq!(totals(&app, Some("business")).1, 5_399 + 5_482);
    assert_sides_add_up(&app);
    // Removing the split with remember forgets it.
    app.save_split(phone, vec![], true).unwrap();
    assert!(app.split_rules().is_empty());
}

#[test]
fn exports_gain_a_side_column_only_when_the_switch_is_on() {
    let app = household();
    let off = app.transactions_csv("2026-11-01", "2026-11-30").unwrap();
    assert!(off.starts_with("Date,Account,Payee,Memo,Amount,Category\r\n"));
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    let on = app.transactions_csv("2026-11-01", "2026-11-30").unwrap();
    assert!(on.starts_with("Date,Account,Payee,Memo,Amount,Category,Side\r\n"));
    assert!(on.contains("ADOBE CREATIVE CLOUD,,-59.99,"));
    assert!(on
        .lines()
        .any(|l| l.contains("ADOBE") && l.ends_with(",Business")));
    assert!(on
        .lines()
        .any(|l| l.contains("COSTCO") && l.ends_with(",Personal")));
}

#[test]
fn a_business_only_export_adds_up_to_business_cash_flow() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    // Part of the Costco run is office supplies for the business.
    app.set_splits(
        line_id(&app, "COSTCO"),
        vec![
            part("Groceries", -16_000, None),
            part("Office supplies", -5_000, Some("business")),
        ],
    )
    .unwrap();
    let csv = app
        .side_transactions_csv("2026-11-01", "2026-11-30", Some("business"))
        .unwrap();
    let cents: i64 = csv
        .lines()
        .skip(1)
        .map(|l| {
            let amount = l.split(',').nth(4).unwrap();
            (amount.parse::<f64>().unwrap() * 100.0).round() as i64
        })
        .sum();
    assert_eq!(-cents, totals(&app, Some("business")).1);
    assert!(csv
        .lines()
        .any(|l| l.contains("COSTCO") && l.contains("Office supplies")));
    assert!(!csv.contains("Groceries"));
    assert!(!csv.contains("ACME PAYROLL"));
    // The workbook and the file name follow the side too.
    assert!(!app
        .side_transactions_xlsx("2026-11-01", "2026-11-30", Some("business"))
        .unwrap()
        .is_empty());
    let dir = tempfile::tempdir().unwrap();
    let path = app
        .export_side_transactions(dir.path(), "2026-11-01", "2026-11-30", Some("business"))
        .unwrap();
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("golden-business-transactions-"));
}

#[test]
fn the_business_has_its_own_budgets_measured_against_business_spending() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    app.set_side_budget("*", 10_000, Some("business")).unwrap();
    app.set_side_budget("*", 300_000, Some("personal")).unwrap();
    let total = |side: Option<&str>| {
        app.side_budget_status("2026-11-10", "month", side)
            .unwrap()
            .into_iter()
            .find(|r| r.category == "Total")
            .unwrap()
    };
    let biz = total(Some("business"));
    assert_eq!((biz.budget_cents, biz.spent_cents), (10_000, 5_999 + 1_240));
    let home = total(Some("personal"));
    assert_eq!((home.budget_cents, home.spent_cents), (300_000, 21_000));
    // The household budget is the personal one; the business budget is kept apart.
    assert_eq!(app.budgets().unwrap().monthly["*"], 300_000);
    assert_eq!(
        app.side_budgets(Some("business")).unwrap().monthly["*"],
        10_000
    );
    // With the switch off there is one budget against all spending, as before.
    app.set_business_enabled(false).unwrap();
    let all = total(None);
    assert_eq!(
        (all.budget_cents, all.spent_cents),
        (300_000, 21_000 + 7_239)
    );
}

#[test]
fn recurring_bills_carry_their_side() {
    let mut app = App::in_memory().unwrap().with_clock(today);
    app.import_statement(
        b"Date,Description,Amount\n08/03/2026,ADOBE,-59.99\n09/03/2026,ADOBE,-59.99\n10/03/2026,ADOBE,-59.99\n11/03/2026,ADOBE,-59.99\n",
        "Biz card",
        "credit",
    )
    .unwrap();
    app.import_statement(
        b"Date,Description,Amount\n08/05/2026,NETFLIX,-15.49\n09/05/2026,NETFLIX,-15.49\n10/05/2026,NETFLIX,-15.49\n11/05/2026,NETFLIX,-15.49\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    let r = app.recurring("2025-12-01", "2026-11-28").unwrap();
    let side = |p: &str| r.iter().find(|x| x.payee == p).unwrap().side.clone();
    assert_eq!(side("ADOBE"), "business");
    assert_eq!(side("NETFLIX"), "personal");
}

#[test]
fn ask_answers_for_the_business_or_the_household() {
    let app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    let a = app
        .ask("How much was business spending this month?")
        .unwrap();
    assert!(a.understood);
    assert!(a.text.starts_with("For the business"), "{}", a.text);
    assert_eq!(a.facts[0].cents, 5_999 + 1_240);
    assert!(a.behind.iter().all(|t| t.side == "business"));
    let p = app
        .ask("What did I spend on the personal side this month?")
        .unwrap();
    assert_eq!(p.facts[0].cents, 21_000);
    let all = app.ask("What did I spend this month?").unwrap();
    assert_eq!(all.facts[0].cents, 21_000 + 7_239);
    // With the switch off, "business" changes nothing.
    app.set_business_enabled(false).unwrap();
    let off = app
        .ask("How much was business spending this month?")
        .unwrap();
    assert_eq!(off.facts[0].cents, 21_000 + 7_239);
}

fn side_of(app: &App, id: i64) -> (String, bool) {
    let t = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap();
    (t.side, t.side_by_hand)
}

#[test]
fn changing_or_forgetting_a_remembered_merchant_moves_its_lines_back() {
    let mut app = App::in_memory().unwrap().with_clock(today);
    app.import_statement(
        b"Date,Description,Amount\n11/01/2026,ZOOM.US,-15.00\n11/08/2026,ZOOM.US,-16.00\n11/15/2026,ZOOM.US,-17.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    let ids: Vec<i64> = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .filter(|t| t.payee.starts_with("ZOOM"))
        .map(|t| t.id)
        .collect();
    let (a, b) = (ids[0], ids[1]);
    assert_eq!(app.move_txn_side(a, "business", true).unwrap(), 2);
    // Moved by the remembered merchant, not by hand.
    assert_eq!(side_of(&app, b), ("business".into(), false));
    // Remembering it as personal instead takes the others back.
    assert_eq!(app.move_txn_side(a, "personal", true).unwrap(), 2);
    assert_eq!(side_of(&app, b), ("personal".into(), false));
    // As does forgetting the merchant.
    app.move_txn_side(a, "business", true).unwrap();
    assert_eq!(side_of(&app, b).0, "business");
    assert_eq!(app.move_txn_side(a, "", true).unwrap(), 2);
    assert_eq!(side_of(&app, b), ("personal".into(), false));
    assert!(app.side_rules().is_empty());
    // A line moved by hand stays where it was put.
    app.set_txn_side(b, "business").unwrap();
    app.move_txn_side(a, "personal", true).unwrap();
    app.move_txn_side(a, "", true).unwrap();
    assert_eq!(side_of(&app, b), ("business".into(), true));
    assert_sides_add_up(&app);
}

#[test]
fn a_refund_moved_by_hand_stays_on_its_side() {
    let mut app = App::in_memory().unwrap().with_clock(today);
    app.import_statement(
        b"Date,Description,Amount\n11/01/2026,STAPLES,-100.00\n11/05/2026,STAPLES,30.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let buy = rows.iter().find(|t| t.amount_cents < 0).unwrap().id;
    let back = rows.iter().find(|t| t.amount_cents > 0).unwrap().id;
    app.move_txn_side(back, "business", false).unwrap();
    assert_eq!(side_of(&app, back), ("business".into(), true));
    // Following the purchase still works for a refund nobody moved by hand.
    app.set_txn_side(back, "").unwrap();
    app.set_txn_side(buy, "business").unwrap();
    assert_eq!(side_of(&app, back), ("business".into(), false));
    app.set_txn_side(buy, "").unwrap();
    assert_eq!(side_of(&app, back), ("personal".into(), false));
}

#[test]
fn a_refund_in_a_closed_month_does_not_follow_its_purchase() {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 12, 15));
    app.import_statement(
        b"Date,Description,Amount\n10/25/2026,STAPLES,-100.00\n11/05/2026,STAPLES,30.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    app.close_month("2026-11").unwrap();
    let rows = app.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let buy = rows.iter().find(|t| t.amount_cents < 0).unwrap().id;
    let back = rows.iter().find(|t| t.amount_cents > 0).unwrap().id;
    app.set_txn_side(buy, "business").unwrap();
    assert_eq!(side_of(&app, back).0, "personal");
}

#[test]
fn an_account_with_lines_in_a_closed_month_cannot_change_side() {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 12, 15));
    app.import_statement(
        b"Date,Description,Amount\n11/04/2026,COSTCO WHOLESALE,-210.00\n12/02/2026,SHELL,-40.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_business_enabled(true).unwrap();
    app.close_month("2026-11").unwrap();
    let acct = account_id(&app, "Checking");
    let err = app.set_account_side(acct, "business").unwrap_err();
    assert!(err.contains("closed"), "{err}");
    // Once the closed line has a side of its own, the account can move.
    app.reopen_month("2026-11").unwrap();
    app.set_txn_side(line_id(&app, "COSTCO"), "personal")
        .unwrap();
    app.close_month("2026-11").unwrap();
    app.set_account_side(acct, "business").unwrap();
    assert_eq!(side_of(&app, line_id(&app, "SHELL")).0, "business");
}

#[test]
fn a_split_across_sides_shows_as_its_parts_in_ask_and_the_full_export() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.set_account_side(account_id(&app, "Biz card"), "business")
        .unwrap();
    app.set_splits(
        line_id(&app, "COSTCO"),
        vec![
            part("Groceries", -16_000, None),
            part("Office supplies", -5_000, Some("business")),
        ],
    )
    .unwrap();
    // Ask lists the business part with the business lines, and the rest on the personal side.
    for (q, side) in [
        ("How much was business spending this month?", "business"),
        (
            "What did I spend on the personal side this month?",
            "personal",
        ),
    ] {
        let a = app.ask(q).unwrap();
        let shown: i64 = a.behind.iter().map(|t| -t.amount_cents).sum();
        assert_eq!(shown, a.facts[0].cents, "{side}: {:?}", a.behind);
        assert!(a.behind.iter().all(|t| t.side == side));
    }
    // The whole-household export gives each part its own row and side, so a filter on the
    // Side column adds up to that side's spending.
    let csv = app.transactions_csv("2026-11-01", "2026-11-30").unwrap();
    let side_spending = |side: &str| -> i64 {
        csv.lines()
            .skip(1)
            .filter(|l| l.ends_with(side))
            .map(|l| (l.split(',').nth(4).unwrap().parse::<f64>().unwrap() * 100.0).round() as i64)
            .filter(|c| *c < 0)
            .map(|c| -c)
            .sum()
    };
    assert_eq!(side_spending(",Business"), totals(&app, Some("business")).1);
    assert_eq!(side_spending(",Personal"), totals(&app, Some("personal")).1);
    assert!(csv.lines().any(|l| l.contains("COSTCO")
        && l.contains("Office supplies")
        && l.ends_with(",Business")));
}

#[test]
fn business_categories_are_offered_only_with_the_business_switch_on() {
    let app = household();
    let choices = app.category_choices().unwrap();
    assert!(!choices.iter().any(|c| c == "Office expense"));
    assert!(!choices.iter().any(|c| c == "Business income"));
    app.set_business_enabled(true).unwrap();
    let choices = app.category_choices().unwrap();
    for c in [
        "Office expense",
        "Supplies",
        "Advertising",
        "Business meals",
        "Business income",
        "Business expenses",
    ] {
        assert!(
            choices.iter().any(|x| x == c),
            "{c} missing from {choices:?}"
        );
    }
    let parents = app.category_parents();
    assert_eq!(
        parents.get("Supplies").map(String::as_str),
        Some("Business expenses")
    );
    let list = app.category_list().unwrap();
    let income = list.iter().find(|c| c.name == "Business income").unwrap();
    assert_eq!(income.kind, "income");
    // Turning it off hides them again.
    app.set_business_enabled(false).unwrap();
    assert!(!app
        .category_choices()
        .unwrap()
        .iter()
        .any(|c| c == "Supplies"));
}

#[test]
fn starter_business_categories_land_on_their_schedule_c_lines() {
    use fin_app::schedule_c::default_line;
    for (c, line) in [
        ("Advertising", "8"),
        ("Business vehicle", "9"),
        ("Fees and commissions", "10"),
        ("Contract labor", "11"),
        ("Business insurance", "15"),
        ("Legal and professional", "17"),
        ("Office expense", "18"),
        ("Software", "18"),
        ("Business rent", "20b"),
        ("Repairs and maintenance", "21"),
        ("Supplies", "22"),
        ("Taxes and licenses", "23"),
        ("Business travel", "24a"),
        ("Business meals", "24b"),
        ("Business phone and internet", "25"),
        ("Wages", "26"),
        ("Other business expense", "27a"),
    ] {
        assert_eq!(default_line(c), line, "{c}");
    }
    assert_eq!(fin_app::business::BUSINESS_STARTERS.len(), 17);
}

#[test]
fn filing_a_personal_line_under_a_business_category_moves_it_to_business_and_undo_puts_it_back() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    let costco = line_id(&app, "COSTCO");
    let before = totals(&app, Some("business"));
    let r = app.set_category(costco, "Supplies", false).unwrap();
    assert!(r.moved_to_business);
    let after = totals(&app, Some("business"));
    assert_eq!(after.1 - before.1, 21000);
    assert_sides_add_up(&app);
    app.undo_category(&r.undo).unwrap();
    assert_eq!(totals(&app, Some("business")), before);
    assert_sides_add_up(&app);
    // A plain household category leaves the side alone, and so does a business category
    // with the switch off.
    let r = app.set_category(costco, "Groceries", false).unwrap();
    assert!(!r.moved_to_business);
    app.set_business_enabled(false).unwrap();
    let r = app.set_category(costco, "Supplies", false).unwrap();
    assert!(!r.moved_to_business);
}

#[test]
fn a_category_the_person_put_under_business_expenses_also_moves_lines() {
    let mut app = household();
    app.set_business_enabled(true).unwrap();
    app.add_category("Trade shows", "expense", Some("Business expenses"))
        .unwrap();
    let costco = line_id(&app, "COSTCO");
    assert!(
        app.set_category(costco, "Trade shows", false)
            .unwrap()
            .moved_to_business
    );
    // Already on Business: nothing to move.
    let adobe = line_id(&app, "ADOBE");
    let card = account_id(&app, "Biz card");
    app.set_account_side(card, "business").unwrap();
    assert!(
        !app.set_category(adobe, "Software", false)
            .unwrap()
            .moved_to_business
    );
    assert_sides_add_up(&app);
}
