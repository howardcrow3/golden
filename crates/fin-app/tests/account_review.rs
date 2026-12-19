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
