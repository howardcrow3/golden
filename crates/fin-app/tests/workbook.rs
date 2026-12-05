//! The household workbook: every sheet is there, money adds up, owners and splits show.
use fin_app::chat::Change;
use fin_app::transactions::SplitPart;
use fin_app::App;
use fin_core::NaiveDate;
use std::collections::BTreeMap;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const CSV: &str = "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/06/2026,COSTCO,-300.00\n10/07/2026,BOOKSHOP,-20.00\n10/08/2026,TRANSFER TO SAVINGS,-1000.00\n";
const CARD: &str = "Date,Description,Amount\n10/09/2026,=HYPERLINK(\"x\"),-45.50\n";

/// Ana and Ben: a joint checking account and Ben's card.
fn couple() -> App {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    app.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(CARD.as_bytes(), "Ben's Visa", "credit")
        .unwrap();
    let mut h = app.household().unwrap();
    h.people[0].name = "Ana".into();
    let mut ben = h.people[0].clone();
    ben.id = String::new();
    ben.name = "Ben".into();
    h.people.push(ben);
    app.save_household(&h).unwrap();
    let ids: Vec<String> = app
        .household()
        .unwrap()
        .people
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let card = app
        .accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == "Ben's Visa")
        .unwrap()
        .id;
    app.set_account_owner(card, &ids[1]).unwrap();
    let txns = app.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let id = |p: &str| txns.iter().find(|t| t.payee == p).unwrap().id;
    app.set_txn_owner(id("BOOKSHOP"), Some(&ids[0])).unwrap();
    app.set_category(id("TRANSFER TO SAVINGS"), "Transfer", false)
        .unwrap();
    let part = |c: &str, n| SplitPart {
        category: c.into(),
        cents: n,
        side: None,
    };
    app.set_splits(
        id("COSTCO"),
        vec![part("Groceries", -20_000), part("Clothing", -10_000)],
    )
    .unwrap();
    app.set_split_owners(id("COSTCO"), &[None, Some(ids[1].clone())])
        .unwrap();
    app.set_budget("Groceries", 50_000).unwrap();
    app.save_scenario(
        "Retire at 58",
        &[Change::RetireAt { person: 0, age: 58 }],
        d(2026, 11, 16),
    )
    .unwrap();
    app
}

/// Each stored part of the zip by name (the writer never compresses).
fn parts(book: &[u8]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut at = 0;
    while book[at..at + 4] == *b"PK\x03\x04" {
        let rd16 = |i: usize| u16::from_le_bytes([book[i], book[i + 1]]) as usize;
        let size = u32::from_le_bytes([book[at + 18], book[at + 19], book[at + 20], book[at + 21]])
            as usize;
        let nlen = rd16(at + 26);
        let name = String::from_utf8(book[at + 30..at + 30 + nlen].to_vec()).unwrap();
        let data = &book[at + 30 + nlen..at + 30 + nlen + size];
        out.insert(name, String::from_utf8(data.to_vec()).unwrap());
        at += 30 + nlen + size;
    }
    out
}

fn sheet(p: &BTreeMap<String, String>, n: usize) -> &str {
    &p[&format!("xl/worksheets/sheet{n}.xml")]
}

fn book(app: &App) -> BTreeMap<String, String> {
    let prep = app.prepare_workbook("2026-10-01", "2026-10-31").unwrap();
    parts(&prep.build(50).unwrap())
}

#[test]
fn every_sheet_is_there_in_order() {
    let p = book(&couple());
    let wb = &p["xl/workbook.xml"];
    let names: Vec<&str> = wb
        .split("<sheet name=\"")
        .skip(1)
        .map(|s| s.split('"').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Summary",
            "Accounts",
            "Transactions",
            "By category",
            "Mine Yours Ours",
            "Budgets",
            "Plan",
            "Projection",
            "Scenarios"
        ]
    );
}

#[test]
fn transactions_show_owner_split_parts_and_what_they_count_as() {
    let p = book(&couple());
    let t = sheet(&p, 3);
    assert!(t.contains(">Part 1 of 2<") && t.contains(">Part 2 of 2<"));
    assert!(t.contains(">Clothing<"));
    assert!(t.contains(">Ana<") && t.contains(">Ben<") && t.contains(">Joint<"));
    assert!(t.contains(">Transfer<"));
    // A payee that looks like a formula stays text.
    assert!(t.contains(">=HYPERLINK(&quot;x&quot;)<"));
    assert_eq!(t.matches("<f>").count(), 1, "only the total is a formula");
    // 5 lines, one split in two: 6 rows; the total is every amount.
    assert!(t.contains("<f>SUM(E4:E9)</f><v>3634.50</v>"), "{t}");
}

#[test]
fn mine_yours_ours_adds_up_to_the_household() {
    let p = book(&couple());
    let s = sheet(&p, 5);
    // Ana: payroll? No: payroll is on the joint account. Ana has the bookshop only.
    // Spending: Ana -20.00; Ben -100.00 clothing and -45.50 card; Joint -200.00 groceries.
    assert!(s.contains("<v>-20.00</v>"));
    assert!(s.contains("<v>-145.50</v>"));
    assert!(s.contains("<v>-200.00</v>"));
    // Household income 5000, spending -365.50; the transfer counts as neither.
    assert!(s.contains("<f>SUM(B4:B6)</f><v>5000.00</v>"), "{s}");
    assert!(s.contains("<f>SUM(C4:C6)</f><v>-365.50</v>"), "{s}");
}

#[test]
fn categories_leave_out_transfers_and_split_by_owner() {
    let p = book(&couple());
    let c = sheet(&p, 4);
    assert!(c.contains(">Groceries<") && c.contains(">Clothing<"));
    assert!(!c.contains(">Transfer<"));
    assert!(
        c.contains("<v>365.50</v>"),
        "total spending is shown positive"
    );
}

#[test]
fn budgets_plan_and_scenarios_are_filled_in() {
    let p = book(&couple());
    let b = sheet(&p, 6);
    assert!(b.contains(">Groceries<") && b.contains("<v>500.00</v>"));
    let plan = sheet(&p, 7);
    assert!(plan.contains(">Chance the money lasts<"));
    assert!(sheet(&p, 8).contains(">Balance (median)<"));
    assert!(sheet(&p, 8).contains("<autoFilter"));
    assert!(plan.contains(">Ana<") && plan.contains(">Ben<"));
    let sc = sheet(&p, 9);
    assert!(sc.contains(">Current plan<") && sc.contains(">Retire at 58<"));
}

#[test]
fn an_empty_household_still_exports() {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    let p = book(&app);
    assert!(sheet(&p, 6).contains("No budgets set yet."));
    assert!(sheet(&p, 9).contains("No saved scenarios yet."));
}

#[test]
fn bad_ranges_are_refused() {
    let app = couple();
    assert!(app.prepare_workbook("2026-10-31", "2026-10-01").is_err());
    assert!(app.prepare_workbook("10/01/2026", "2026-10-31").is_err());
}

#[test]
fn saves_where_chosen_with_an_xlsx_name_even_after_the_trial() {
    let app = couple();
    app.db().set_setting("first_run", "2026-01-01").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let prep = app.prepare_workbook("2026-10-01", "2026-10-31").unwrap();
    let path = App::save_workbook(prep, &dir.path().join("for our accountant")).unwrap();
    assert_eq!(path, dir.path().join("for our accountant.xlsx"));
    assert_eq!(&std::fs::read(&path).unwrap()[..2], b"PK");
    // A name with a dot in it keeps all of it; one already ending in .xlsx (any case) is kept.
    std::fs::write(dir.path().join("Taxes 2026.xlsx"), b"keep me").unwrap();
    let prep = app.prepare_workbook("2026-10-01", "2026-10-31").unwrap();
    let path = App::save_workbook(prep, &dir.path().join("Taxes 2026.v2")).unwrap();
    assert_eq!(path, dir.path().join("Taxes 2026.v2.xlsx"));
    assert_eq!(
        std::fs::read(dir.path().join("Taxes 2026.xlsx")).unwrap(),
        b"keep me"
    );
    let prep = app.prepare_workbook("2026-10-01", "2026-10-31").unwrap();
    let path = App::save_workbook(prep, &dir.path().join("Budget.XLSX")).unwrap();
    assert_eq!(path, dir.path().join("Budget.XLSX"));
    assert_eq!(
        fin_app::workbook::workbook_file_name(d(2026, 12, 3)),
        "golden-household-2026-12-03.xlsx"
    );
}
