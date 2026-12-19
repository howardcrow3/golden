//! All accounts: every account with where its figures come from, the statements that brought
//! in nothing, Read statements again, and accounts at other banks made from transfers.
use fin_app::App;
use fin_core::NaiveDate;

/// A one-page text PDF of `text`, one line per text line (made-up statements only).
fn pdf(text: &str) -> Vec<u8> {
    let mut content = String::from("BT /F1 8 Tf 10 TL 30 770 Td\n");
    for l in text.lines() {
        let esc = l
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        content.push_str(&format!("({esc}) Tj T*\n"));
    }
    content.push_str("ET");
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 10).unwrap())
}

/// Part of a monthly Fidelity report: one IRA, no activity (made-up names and numbers).
const IRA: &str = "INVESTMENT REPORT November 1, 2026 - November 30, 2026
Fidelity Investments
Account # 111-224190
SAM SAMPLE - TRADITIONAL IRA
Account Summary
Beginning Account Value $40,000.00
Ending Account Value $41,250.00
Holdings
Mutual Funds
FIDELITY 500 INDEX FUND (FXAIX) $40,000.00 200.000 $206.2500 $41,250.00 $30,000.00 $11,250.00
Total Holdings $40,000.00 $41,250.00";

/// Part of the same report: the cash account, with a wire to a Wells Fargo account Golden has
/// no statement for.
const CASH: &str = "INVESTMENT REPORT November 1, 2026 - November 30, 2026
Fidelity Investments
Account # Z99-001464
SAM SAMPLE AND ALEX SAMPLE - JOINT WROS
Account Summary
Beginning Account Value $10,000.00
Ending Account Value $5,000.00
Activity
Deposits
11/14 Deposit Acme Payroll $3,000.00
Withdrawals
11/20 Wire Tfr To Bank WD00000001 WELLS FARGO BANK, NA ******2103 -$5,000.00
Total Withdrawals -$5,000.00
Bill Payments
11/05 Carrington Ms Payment -$2,100.00
11/18 Bank Of America ******5108 -$900.00
Total Bill Payments -$3,000.00";

#[test]
fn statements_kept_without_being_brought_in_are_listed_and_read_again() {
    let mut a = app();
    // As statements filed before the fix were: in the vault, nothing brought in.
    a.vault_add(
        "2026 November 30 Fidelity statement pages 35-36.pdf",
        &pdf(IRA),
    )
    .unwrap();
    a.vault_add(
        "2026 November 30 Fidelity statement pages 12-17.pdf",
        &pdf(CASH),
    )
    .unwrap();
    let r = a.accounts_review().unwrap();
    assert!(r.accounts.is_empty());
    assert_eq!(r.missing_accounts, 2);
    assert_eq!(r.unread.len(), 2);
    assert!(
        r.unread
            .iter()
            .all(|u| u.reason.contains("isn't in Golden yet")),
        "{:#?}",
        r.unread
    );

    let report = a.reread_statements().unwrap();
    assert_eq!(report.statements, 2);
    let r = a.accounts_review().unwrap();
    assert!(r.unread.is_empty(), "{:#?}", r.unread);
    let ira = r
        .accounts
        .iter()
        .find(|x| x.last4.as_deref() == Some("4190"))
        .unwrap();
    assert_eq!(ira.balance_cents, 4_125_000);
    assert_eq!(ira.institution.as_deref(), Some("Fidelity"));
    assert_eq!(ira.kind_label.as_deref(), Some("Traditional IRA"));
    assert_eq!(ira.as_of.as_deref(), Some("2026-11-30"));
    assert_eq!(
        ira.source.as_ref().unwrap().name,
        "2026 November 30 Fidelity statement pages 35-36.pdf"
    );
    assert!(ira.needs.is_none(), "{:?}", ira.needs);
    let cash = r
        .accounts
        .iter()
        .find(|x| x.last4.as_deref() == Some("1464"))
        .unwrap();
    assert_eq!(cash.balance_cents, 500_000);
    assert!(cash.needs.is_none(), "{:?}", cash.needs);

    // The Wells Fargo account the wire went to: made, the transfer logged on it, flagged.
    let wf = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("Wells Fargo"))
        .unwrap();
    assert_eq!(wf.last4.as_deref(), Some("2103"));
    assert_eq!(wf.balance_cents, 500_000);
    assert!(
        wf.needs
            .as_deref()
            .unwrap()
            .contains("Wells Fargo statement"),
        "{:?}",
        wf.needs
    );
    assert_eq!(r.assets_cents, 4_125_000 + 500_000 + 500_000);

    // The mortgage the payments go to: a loan with no balance yet, asking for its statement,
    // shown on Loans with that reason. The payment itself stays where it was.
    let loan = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("Carrington Mortgage"))
        .unwrap();
    assert_eq!(loan.kind, "loan");
    assert_eq!(loan.balance_cents, 0);
    assert!(loan
        .needs
        .as_deref()
        .unwrap()
        .contains("Carrington Mortgage statement"));
    let plan = a.debt_plan(0).unwrap();
    let d = plan.debts.iter().find(|d| d.name == loan.name).unwrap();
    assert!(d.needs.is_some());
    let p = d.payments.as_ref().unwrap();
    assert_eq!((p.typical_cents, p.count), (210_000, 1));
    assert_eq!(p.last_day, "2026-11-05");

    // The card the bill payment went to: a Bank of America card ending 5108, a debt with no
    // balance yet, asking for its statement. The payment isn't logged as money arriving there.
    let card = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("Bank of America"))
        .unwrap();
    assert_eq!(card.kind, "credit");
    assert_eq!(card.last4.as_deref(), Some("5108"));
    assert_eq!(card.balance_cents, 0);
    assert!(card
        .needs
        .as_deref()
        .unwrap()
        .contains("Bank of America statement"));
    assert_eq!(card.payments.as_ref().unwrap().typical_cents, 90_000);
    assert!(plan.debts.iter().any(|d| d.name == card.name));

    // Reading again changes nothing.
    a.reread_statements().unwrap();
    let again = a.accounts_review().unwrap();
    assert_eq!(again.accounts.len(), 5);
    let bal: Vec<i64> = again.accounts.iter().map(|x| x.balance_cents).collect();
    let before: Vec<i64> = r.accounts.iter().map(|x| x.balance_cents).collect();
    assert_eq!(bal, before);
    let card_again = again.accounts.iter().find(|x| x.id == card.id).unwrap();
    assert_eq!(card_again.payments.as_ref().unwrap().count, 1);
}

#[test]
fn payments_seen_give_the_usual_amount_and_how_often() {
    use fin_app::statement_data::payments_seen;
    let monthly: Vec<(String, i64)> = ["2026-08-01", "2026-09-01", "2026-10-02", "2026-11-01"]
        .iter()
        .map(|d| (d.to_string(), 1_500_000))
        .collect();
    let p = payments_seen(&monthly).unwrap();
    assert_eq!(p.cadence, "monthly");
    assert_eq!((p.typical_cents, p.count), (1_500_000, 4));
    assert_eq!(p.last_day, "2026-11-01");
    let q: Vec<(String, i64)> = ["2026-02-15", "2026-05-15", "2026-08-15"]
        .iter()
        .map(|d| (d.to_string(), 90_000))
        .collect();
    assert_eq!(payments_seen(&q).unwrap().cadence, "quarterly");
    assert!(payments_seen(&[]).is_none());
}

#[test]
fn a_page_with_no_account_says_so() {
    let a = app();
    a.vault_add(
        "2026 November 30 Fidelity statement page 9.pdf",
        &pdf("Important information about your statement\nPlease review your statement promptly."),
    )
    .unwrap();
    let r = a.accounts_review().unwrap();
    assert_eq!(r.unread.len(), 1);
    assert!(r.unread[0].reason.contains("doesn't read as a statement"));
}

/// Two months of a joint account each taking money in from a Vanguard 529 and moving money
/// between banks both ways (made-up names and numbers).
const JAN_2300: &str = "INVESTMENT REPORT January 1, 2026 - January 31, 2026
Fidelity Investments
Account # Z99-002300
SAM SAMPLE AND ALEX SAMPLE - JOINT WROS
Account Summary
Beginning Account Value $1,000.00
Ending Account Value $45,544.00
Activity
Deposits
01/28 Deposit Vgi 529 Ach Deposit $45,594.00
01/29 Transfer From Chase Checking xxxx4421 $2,500.00
Total Deposits $48,094.00
Withdrawals
01/30 Schwab Roth IRA Xfer ...7788 -$2,000.00
Total Withdrawals -$2,000.00
Bill Payments
01/15 American Express Ach Pmt -$1,100.00
01/20 First Tech Federal Cred P -$450.00
Total Bill Payments -$1,550.00";

const JUL_1464: &str = "INVESTMENT REPORT July 1, 2026 - July 31, 2026
Fidelity Investments
Account # Z99-001464
SAM SAMPLE AND ALEX SAMPLE - JOINT WROS
Account Summary
Beginning Account Value $2,000.00
Ending Account Value $50,000.00
Activity
Deposits
07/22 Deposit Vgi 529 Ach Deposit $48,000.00
Total Deposits $48,000.00";

#[test]
fn money_in_from_a_529_is_a_transfer_from_that_account_not_pay() {
    let mut a = app();
    a.vault_add(
        "2026 January 31 Fidelity Joint brokerage 2300.pdf",
        &pdf(JAN_2300),
    )
    .unwrap();
    a.vault_add(
        "2026 July 31 Fidelity Joint brokerage 1464.pdf",
        &pdf(JUL_1464),
    )
    .unwrap();
    a.reread_statements().unwrap();
    let r = a.accounts_review().unwrap();
    let names: Vec<&str> = r.accounts.iter().map(|x| x.name.as_str()).collect();

    // One Vanguard 529 for both deposits, made from them and asking for its statement. Money
    // that left it doesn't make it read as owing.
    let vg: Vec<_> = r
        .accounts
        .iter()
        .filter(|x| x.institution.as_deref() == Some("Vanguard"))
        .collect();
    assert_eq!(vg.len(), 1, "{names:?}");
    assert_eq!(vg[0].name, "Vanguard 529");
    assert_eq!(vg[0].kind, "investment");
    assert_eq!(vg[0].balance_cents, 0);
    assert!(vg[0]
        .needs
        .as_deref()
        .unwrap()
        .contains("Vanguard statement"));

    // The Chase checking account money came from, and the Schwab Roth IRA money went to.
    let chase = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("Chase"))
        .unwrap();
    assert_eq!(
        (chase.kind.as_str(), chase.last4.as_deref()),
        ("checking", Some("4421"))
    );
    assert_eq!(chase.balance_cents, 0);
    let schwab = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("Charles Schwab"))
        .unwrap();
    assert_eq!(
        (schwab.kind.as_str(), schwab.last4.as_deref()),
        ("retirement", Some("7788"))
    );
    assert_eq!(schwab.balance_cents, 200_000);

    // Paying a card or a bank by name: those debts, balance unknown, asking for statements.
    let amex = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("American Express"))
        .unwrap();
    assert_eq!((amex.kind.as_str(), amex.balance_cents), ("credit", 0));
    let ftfcu = r
        .accounts
        .iter()
        .find(|x| x.institution.as_deref() == Some("First Tech Federal Credit Union"))
        .unwrap();
    assert_eq!(ftfcu.name, "First Tech Federal Credit Union card or loan");
    assert_eq!(ftfcu.payments.as_ref().unwrap().typical_cents, 45_000);
    assert_eq!(r.debts_cents, 0);
    let debts: Vec<String> = a
        .debt_plan(0)
        .unwrap()
        .debts
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(debts.len(), 2, "{debts:?}");

    // Every line on both sides is a transfer, card payments too, so none of it is pay,
    // spending or a recurring bill.
    let lines = a.all_transactions("2026-01-01", "2026-12-31").unwrap();
    for l in &lines {
        assert_eq!(
            l.category.as_deref(),
            Some("Transfer"),
            "{} {}",
            l.account,
            l.payee
        );
    }
    assert!(a
        .recurring("2026-01-01", "2026-12-31")
        .unwrap()
        .iter()
        .all(|x| !x.payee.to_lowercase().contains("vgi")));

    // Each line links to the statement that prints it, not another month's that names the
    // same deposit.
    let deposits: Vec<i64> = lines
        .iter()
        .filter(|l| l.payee == "Deposit Vgi 529 Ach Deposit")
        .map(|l| l.id)
        .collect();
    assert_eq!(deposits.len(), 2);
    for s in a.line_sources(&deposits).unwrap() {
        let doc = s.statement.unwrap().name;
        if s.day == "2026-01-28" {
            assert_eq!(doc, "2026 January 31 Fidelity Joint brokerage 2300.pdf");
        } else {
            assert_eq!(doc, "2026 July 31 Fidelity Joint brokerage 1464.pdf");
        }
    }

    // Reading again changes nothing.
    a.reread_statements().unwrap();
    let again = a.accounts_review().unwrap();
    assert_eq!(again.accounts.len(), r.accounts.len());
}
