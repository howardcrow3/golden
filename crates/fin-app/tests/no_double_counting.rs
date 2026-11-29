//! Howard's standing rule: no expense or income is ever counted twice, however the same money
//! reaches Golden. Each test feeds one purchase, pay cheque or payment in by more than one route
//! and checks the cash-flow totals still add up to what really happened.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}
fn today() -> NaiveDate {
    d(2026, 11, 28)
}

fn app() -> App {
    App::in_memory().unwrap().with_clock(today)
}

/// (income, spending) in cents over the autumn.
fn totals(app: &App) -> (i64, i64) {
    let rows = app.cash_flow(d(2026, 8, 1), today(), "month").unwrap();
    (
        rows.iter().map(|r| r.income_cents).sum(),
        rows.iter().map(|r| r.spending_cents).sum(),
    )
}

#[test]
fn overlapping_statements_that_describe_lines_differently_count_each_once() {
    let mut app = app();
    // September to mid October, as the bank's CSV writes it.
    let first = "Date,Description,Amount\n\
        09/01/2026,ACME PAYROLL,4000.00\n\
        09/12/2026,GROCERY MART #0412,-210.55\n\
        10/01/2026,ACME PAYROLL,4000.00\n\
        10/09/2026,SHELL OIL 5744,-48.20\n";
    // Early October to November from another download: the same October lines, one dated a
    // day later and both worded differently, plus November's own lines.
    let second = "Date,Description,Amount\n\
        10/01/2026,Acme Payroll Direct Dep,4000.00\n\
        10/10/2026,Shell Oil,-48.20\n\
        11/01/2026,ACME PAYROLL,4000.00\n\
        11/11/2026,GROCERY MART,-199.10\n";
    app.import_statement(first.as_bytes(), "Checking", "checking")
        .unwrap();
    let r = app
        .import_statement(second.as_bytes(), "Checking", "checking")
        .unwrap();
    assert_eq!(r.added, 2, "only November is new");
    assert_eq!(totals(&app), (1_200_000, 21_055 + 4_820 + 19_910));
}

#[test]
fn two_real_identical_purchases_stay_two_through_a_repeat_import() {
    let mut app = app();
    let file = "Date,Description,Amount\n\
        11/03/2026,BLUE BOTTLE COFFEE,-4.50\n\
        11/03/2026,BLUE BOTTLE COFFEE,-4.50\n";
    app.import_statement(file.as_bytes(), "Checking", "checking")
        .unwrap();
    let again = app
        .import_statement(file.as_bytes(), "Checking", "checking")
        .unwrap();
    assert_eq!(again.added, 0);
    assert_eq!(totals(&app), (0, 900));
    // A later file with one more coffee on the 3rd adds only that one.
    let more = "Date,Description,Amount\n\
        11/03/2026,BLUE BOTTLE COFFEE,-4.50\n\
        11/03/2026,BLUE BOTTLE COFFEE,-4.50\n\
        11/03/2026,BLUE BOTTLE COFFEE,-4.50\n";
    let r = app
        .import_statement(more.as_bytes(), "Checking", "checking")
        .unwrap();
    assert_eq!(r.added, 1);
    assert_eq!(totals(&app), (0, 1_350));
}

#[test]
fn a_card_payment_seen_from_both_accounts_is_neither_income_nor_spending() {
    let mut app = app();
    let checking = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/15/2026,CHASE CARD AUTOPAY,-640.00\n";
    let card = "Date,Description,Amount\n\
        11/02/2026,HARDWARE STORE,-640.00\n\
        11/16/2026,AUTOMATIC PAYMENT - THANK YOU,640.00\n";
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(card.as_bytes(), "Visa card", "credit")
        .unwrap();
    // The hardware purchase is the only spending; the payment moves money between the
    // household's own accounts.
    assert_eq!(totals(&app), (300_000, 64_000));
}

#[test]
fn the_same_statement_imported_under_two_file_names_counts_once() {
    let mut app = app();
    let file = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/05/2026,ELECTRIC CO,-120.00\n";
    app.import_file("checking-nov.csv", file.as_bytes(), "Checking", "checking")
        .unwrap();
    let r = app
        .import_file(
            "Checking Nov (1).csv",
            file.as_bytes(),
            "Checking",
            "checking",
        )
        .unwrap();
    assert_eq!(r.added, 0);
    assert_eq!(totals(&app), (300_000, 12_000));
}

#[test]
fn the_same_amount_in_two_different_accounts_is_two_purchases() {
    // Not a duplicate: each person bought lunch on their own card.
    let mut app = app();
    let line = "Date,Description,Amount\n11/07/2026,CAFE ROMA,-18.00\n";
    app.import_statement(line.as_bytes(), "Visa card", "credit")
        .unwrap();
    app.import_statement(line.as_bytes(), "Amex card", "credit")
        .unwrap();
    assert_eq!(totals(&app), (0, 3_600));
}

#[test]
fn a_partial_refund_lowers_spending_instead_of_counting_as_income() {
    let mut app = app();
    let card = "Date,Description,Amount\n\
        10/02/2026,OUTDOOR GEAR CO,-250.00\n\
        10/20/2026,OUTDOOR GEAR CO,60.00\n\
        11/01/2026,OUTDOOR GEAR CO,40.00\n";
    app.import_statement(card.as_bytes(), "Visa card", "credit")
        .unwrap();
    // $250 spent, $100 of it returned: $150 of spending and no income.
    assert_eq!(totals(&app), (0, 15_000));
    // By category, October shows the $250 less the $60 back, and November the $40 back.
    let oct: i64 = app
        .categories(d(2026, 10, 15), "month", false)
        .unwrap()
        .iter()
        .map(|r| r.cents)
        .sum();
    assert_eq!(oct, 19_000);
    assert!(app
        .categories(d(2026, 11, 15), "month", true)
        .unwrap()
        .is_empty());
    // Re-running the matching changes nothing.
    app.mark_refunds().unwrap();
    assert_eq!(totals(&app), (0, 15_000));
}

#[test]
fn refunds_never_add_up_to_more_than_the_purchase() {
    let mut app = app();
    let card = "Date,Description,Amount\n\
        10/02/2026,OUTDOOR GEAR CO,-50.00\n\
        10/20/2026,OUTDOOR GEAR CO,30.00\n\
        10/25/2026,OUTDOOR GEAR CO,30.00\n";
    app.import_statement(card.as_bytes(), "Visa card", "credit")
        .unwrap();
    // The first $30 is part of the $50 returned; the second can't be, so it stays money in.
    assert_eq!(totals(&app), (3_000, 2_000));
}

#[test]
fn money_from_another_payee_or_filed_as_pay_is_not_a_refund() {
    let mut app = app();
    let checking = "Date,Description,Amount\n\
        10/02/2026,OUTDOOR GEAR CO,-250.00\n\
        10/20/2026,ZELLE FROM JANE DOE,60.00\n\
        11/01/2026,ACME PAYROLL,3000.00\n";
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    assert_eq!(totals(&app), (306_000, 25_000));
}

#[test]
fn a_purchase_paid_through_a_wallet_funded_from_checking_counts_once() {
    let mut app = app();
    // Checking shows the wallet pulling the money; the wallet's own export shows the money
    // arriving and the shop it paid.
    let checking = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/09/2026,PAYPAL INST XFER,-75.00\n";
    let wallet = "Date,Description,Amount\n\
        11/09/2026,Bank deposit to PayPal account,75.00\n\
        11/09/2026,ETSY SELLER SHOP,-75.00\n";
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(wallet.as_bytes(), "PayPal", "checking")
        .unwrap();
    assert_eq!(totals(&app), (300_000, 7_500));
}

#[test]
fn a_move_to_savings_that_lands_days_later_is_neither_income_nor_spending() {
    let mut app = app();
    let checking = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/20/2026,ONLINE TRANSFER TO SAV 9911,-500.00\n";
    let savings = "Date,Description,Amount\n\
        11/23/2026,TRANSFER FROM CHK 4821,500.00\n\
        11/30/2026,INTEREST PAYMENT,1.25\n";
    app.import_statement(savings.as_bytes(), "Savings", "savings")
        .unwrap();
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    // Re-importing either side again changes nothing.
    app.import_statement(savings.as_bytes(), "Savings", "savings")
        .unwrap();
    let rows = app
        .cash_flow(d(2026, 8, 1), d(2026, 11, 30), "month")
        .unwrap();
    let inc: i64 = rows.iter().map(|r| r.income_cents).sum();
    let out: i64 = rows.iter().map(|r| r.spending_cents).sum();
    assert_eq!((inc, out), (300_125, 0));
}

#[test]
fn spending_by_category_always_adds_up_to_the_month_total() {
    let mut app = app();
    let checking = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/03/2026,TARGET #1234,-80.00\n\
        11/06/2026,TARGET RETURN,80.00\n\
        11/08/2026,COSTCO WHSE,-300.00\n\
        11/10/2026,ONLINE TRANSFER TO SAV 9911,-500.00\n\
        11/15/2026,CHASE CARD AUTOPAY,-120.00\n";
    let card = "Date,Description,Amount\n\
        11/02/2026,OUTDOOR GEAR CO,-120.00\n\
        11/12/2026,OUTDOOR GEAR CO,20.00\n\
        11/16/2026,AUTOMATIC PAYMENT - THANK YOU,120.00\n";
    let savings = "Date,Description,Amount\n11/11/2026,TRANSFER FROM CHK,500.00\n";
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(card.as_bytes(), "Visa card", "credit")
        .unwrap();
    app.import_statement(savings.as_bytes(), "Savings", "savings")
        .unwrap();
    // Split the Costco run across two categories.
    let costco = app
        .transactions("2026-11-01", "2026-11-30", false)
        .unwrap()
        .into_iter()
        .find(|r| r.payee.starts_with("COSTCO"))
        .unwrap()
        .id;
    app.set_splits(
        costco,
        vec![
            fin_app::transactions::SplitPart {
                category: "Groceries".into(),
                cents: -20_000,
                side: None,
            },
            fin_app::transactions::SplitPart {
                category: "Household".into(),
                cents: -10_000,
                side: None,
            },
        ],
    )
    .unwrap();
    let month = app
        .cash_flow(d(2026, 11, 1), d(2026, 11, 30), "month")
        .unwrap()
        .remove(0);
    // Costco $300 and the gear $120 less $20 back; the Target pair, the savings move and the
    // card payment don't count.
    assert_eq!(
        (month.income_cents, month.spending_cents),
        (300_000, 40_000)
    );
    let by_cat: i64 = app
        .categories(d(2026, 11, 15), "month", false)
        .unwrap()
        .iter()
        .map(|r| r.cents)
        .sum();
    assert_eq!(by_cat, month.spending_cents);
    let income_by_cat: i64 = app
        .categories(d(2026, 11, 15), "month", true)
        .unwrap()
        .iter()
        .map(|r| r.cents)
        .sum();
    assert_eq!(income_by_cat, month.income_cents);
}

#[test]
fn the_same_month_downloaded_as_csv_and_as_ofx_counts_once() {
    let mut app = app();
    let csv = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/15/2026,SHELL OIL 5744,-40.00\n";
    let ofx = "OFXHEADER:100\nDATA:OFXSGML\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKTRANLIST>\n\
        <STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261101<TRNAMT>3000.00<FITID>A1<NAME>ACME PAYROLL DIR DEP</STMTTRN>\n\
        <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261115<TRNAMT>-40.00<FITID>A2<NAME>SHELL OIL</STMTTRN>\n\
        </BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
    app.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let r = app
        .import_statement(ofx.as_bytes(), "Checking", "checking")
        .unwrap();
    assert_eq!(r.added, 0);
    assert_eq!(totals(&app), (300_000, 4_000));
}

#[test]
fn a_card_export_that_writes_charges_as_positive_still_matches_the_other_download() {
    let mut app = app();
    // One download writes charges negative, the issuer's other export writes them positive.
    let negative = "Date,Description,Amount\n\
        11/02/2026,HARDWARE STORE,-64.00\n\
        11/09/2026,CAFE ROMA,-18.00\n\
        11/16/2026,AUTOMATIC PAYMENT - THANK YOU,82.00\n";
    let positive = "Date,Description,Amount\n\
        11/02/2026,HARDWARE STORE,64.00\n\
        11/09/2026,CAFE ROMA,18.00\n\
        11/16/2026,AUTOMATIC PAYMENT - THANK YOU,-82.00\n\
        11/20/2026,BOOK SHOP,25.00\n";
    app.import_statement(negative.as_bytes(), "Amex card", "credit")
        .unwrap();
    let r = app
        .import_statement(positive.as_bytes(), "Amex card", "credit")
        .unwrap();
    assert_eq!(r.added, 1, "only the book shop is new");
    let (_, out) = totals(&app);
    assert_eq!(out, 6_400 + 1_800 + 2_500);
}

#[test]
fn buying_and_selling_inside_a_brokerage_account_is_not_spending_or_income() {
    let mut app = app();
    let checking = "Date,Description,Amount\n\
        11/01/2026,ACME PAYROLL,3000.00\n\
        11/03/2026,ONLINE TRANSFER TO BROKERAGE,-1000.00\n";
    let brokerage = "Date,Description,Amount\n\
        11/04/2026,ELECTRONIC FUNDS TRANSFER RECEIVED,1000.00\n\
        11/05/2026,YOU BOUGHT VANGUARD TOTAL STOCK MARKET ETF (VTI),-1000.00\n\
        11/20/2026,DIVIDEND RECEIVED VTI,12.00\n\
        11/20/2026,REINVESTMENT VTI,-12.00\n\
        11/25/2026,YOU SOLD VTI,400.00\n";
    app.import_statement(checking.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(brokerage.as_bytes(), "Brokerage", "investment")
        .unwrap();
    // Pay and the dividend are income; moving the money in and trading it is neither.
    assert_eq!(totals(&app), (301_200, 0));
}

#[test]
fn trade_words_only_matter_in_investment_accounts() {
    let mut app = app();
    // In a checking account a shop called "Buy Buy Baby" is just a shop.
    app.import_statement(
        b"Date,Description,Amount\n11/05/2026,BUY BUY BABY,-80.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert_eq!(totals(&app), (0, 8_000));
}

#[test]
fn trades_imported_before_they_were_recognised_are_fixed_by_the_next_import() {
    let db = fin_db::Db::open_in_memory().unwrap();
    let acct = db
        .add_account("Brokerage", "investment", None, None)
        .unwrap();
    // An older import filed the buy as nothing at all.
    db.add_txn(&fin_db::ledger::NewTxn {
        account: acct,
        day: d(2026, 11, 5),
        amount: fin_core::Money::from_cents(-100_000),
        payee: "YOU BOUGHT VTI".into(),
        memo: String::new(),
        category: None,
        stream: None,
    })
    .unwrap();
    let mut app = App::new(db).with_clock(today);
    assert_eq!(totals(&app), (0, 100_000));
    app.import_statement(
        b"Date,Description,Amount\n11/20/2026,DIVIDEND RECEIVED VTI,12.00\n",
        "Brokerage",
        "investment",
    )
    .unwrap();
    assert_eq!(totals(&app), (1_200, 0));
}
