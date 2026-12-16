use super::*;

const COMBINED: &str = include_str!("../../testdata/fidelity_combined.txt");

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn cents(v: &[ParsedTxn]) -> Vec<i64> {
    v.iter().map(|t| t.amount.cents()).collect()
}

#[test]
fn a_combined_statement_reads_every_account() {
    let s = parse(COMBINED).expect("an investment statement");
    assert!(s.institution.starts_with("Fidelity"), "{}", s.institution);
    assert_eq!(s.period_start, Some(d(2026, 1, 1)));
    assert_eq!(s.period_end, Some(d(2026, 1, 31)));
    let last4: Vec<&str> = s.accounts.iter().map(|a| a.last4.as_str()).collect();
    assert_eq!(last4, ["0645", "8397", "2388"]);
}

#[test]
fn an_individual_account_has_its_owner_beneficiary_values_holdings_and_activity() {
    let s = parse(COMBINED).unwrap();
    let a = &s.accounts[0];
    assert_eq!(a.number, "Z23-450645");
    assert_eq!(a.kind, AccountType::Individual);
    assert_eq!(a.owners, ["Alex Sample"]);
    assert_eq!(a.beneficiaries, ["Jordan Sample"]);
    assert_eq!(a.beginning, Some(Money::from_cents(5_000_000)));
    assert_eq!(a.ending, Some(Money::from_cents(5_123_456)));
    let h: Vec<(Option<&str>, i64, AssetKind, bool)> = a
        .holdings
        .iter()
        .map(|h| (h.symbol.as_deref(), h.value.cents(), h.kind, h.single_stock))
        .collect();
    assert_eq!(
        h,
        [
            (Some("SPAXX"), 423_456, AssetKind::Cash, false),
            (Some("AAPL"), 2_300_000, AssetKind::Stock, true),
            (Some("FXAIX"), 2_400_000, AssetKind::Stock, false),
        ]
    );
    assert_eq!(a.holdings[1].name, "Apple Inc");
    assert_eq!(a.holdings[1].quantity, Some(100.0));
    assert_eq!(a.holdings[1].price_cents, Some(23_000));
    // Trades, income, a deposit and a withdrawal; the money-market sweep lines are left out.
    assert_eq!(
        cents(&a.activity),
        [-220_000, 200_000, 1_234, 2_500, 100_000, -50_000]
    );
    assert_eq!(a.activity[0].day, d(2026, 1, 15));
    assert_eq!(a.activity[0].payee, "Apple Inc You Bought");
    assert_eq!(a.activity[4].payee, "Electronic Funds Transfer Received");
}

#[test]
fn a_joint_account_names_both_owners_and_a_december_line_is_last_year() {
    let s = parse(COMBINED).unwrap();
    let a = &s.accounts[1];
    assert_eq!(a.kind, AccountType::Joint);
    assert_eq!(a.owners, ["Alex Sample", "Jordan Sample"]);
    assert_eq!(a.holdings.len(), 2);
    assert_eq!(a.holdings[0].kind, AssetKind::Bond);
    assert_eq!(a.activity[0].day, d(2025, 12, 31));
}

#[test]
fn a_roth_ira_is_a_retirement_account() {
    let s = parse(COMBINED).unwrap();
    let a = &s.accounts[2];
    assert_eq!(a.kind, AccountType::RothIra);
    assert!(a.kind.is_retirement());
    assert_eq!(a.ending, Some(Money::from_cents(10_191_976)));
    assert_eq!(cents(&a.activity), [700_000, -700_000]);
}

#[test]
fn one_part_of_a_split_statement_reads_on_its_own() {
    let start = COMBINED
        .find("INVESTMENT REPORT January 1, 2026 - January 31, 2026 Page 8")
        .unwrap();
    let part = &COMBINED[start..];
    let s = parse(part).unwrap();
    assert_eq!(s.accounts.len(), 1);
    assert_eq!(s.accounts[0].last4, "2388");
    assert_eq!(s.period_end, Some(d(2026, 1, 31)));
}

#[test]
fn a_bank_statement_or_bill_is_not_an_investment_statement() {
    assert!(parse(
        "Checking statement\nBeginning balance $1.00\n10/01 PAYROLL 5.00\nEnding balance $6.00"
    )
    .is_none());
    assert!(parse("PUGET SOUND ENERGY\nAmount Due $142.37").is_none());
}

#[test]
fn custodial_registration_names_the_child() {
    let (owners, minor) = registration_people("JORDAN SAMPLE CUST FOR RILEY SAMPLE UTMA WA");
    assert_eq!(owners, ["Jordan Sample"]);
    assert_eq!(minor.as_deref(), Some("Riley Sample"));
}

#[test]
fn account_numbers_and_types() {
    assert_eq!(
        account_number("Account # Z23-450645"),
        Some(("Z23-450645".into(), "0645".into()))
    );
    assert_eq!(
        account_number("Account Number: XXXX-1234"),
        Some(("XXXX-1234".into(), "1234".into()))
    );
    assert_eq!(account_number("Your account is great"), None);
    assert_eq!(
        account_type("JANE DOE - ROLLOVER IRA"),
        Some(AccountType::RolloverIra)
    );
    assert_eq!(
        account_type("JANE DOE - IRA"),
        Some(AccountType::TraditionalIra)
    );
    assert_eq!(
        account_type("HEALTH SAVINGS ACCOUNT"),
        Some(AccountType::Hsa)
    );
    assert_eq!(account_type("BIRAX"), None);
}

#[test]
fn numbers() {
    assert_eq!(number("$230.0000"), Some((230.0, true, 4)));
    assert_eq!(number("-$2,200.00"), Some((-2200.0, true, 2)));
    assert_eq!(number("$-5.00"), Some((-5.0, true, 2)));
    assert_eq!(number("4,234.560"), Some((4234.56, false, 3)));
    assert_eq!(number("(5.00)"), Some((-5.0, false, 2)));
    assert_eq!(number("-"), None);
    assert_eq!(money("1.0000"), None);
}

#[test]
fn an_investment_report_is_classed_as_a_brokerage_statement() {
    assert_eq!(
        crate::docclass::classify(COMBINED),
        crate::docclass::Kind::BrokerageStatement
    );
}

/// Laid out like a real Fidelity page's text (made-up person and figures): headings run onto
/// the registration line, entries spread over several lines, a name on one line and its
/// figures on the next, prices without a dollar sign, and the only bank named is where a wire
/// went.
const GLUED: &str = include_str!("../../testdata/fidelity_glued_layout.txt");

#[test]
fn a_statement_laid_out_like_fidelitys_real_text_reads_fully() {
    let s = parse(GLUED).unwrap();
    assert_eq!(s.institution, crate::billers::find(GLUED).unwrap().name);
    assert!(s.institution.starts_with("Fidelity"));
    let a = &s.accounts[0];
    assert_eq!(a.last4, "1234");
    assert_eq!(a.kind, AccountType::Joint);
    assert_eq!(a.registration, "SAM Q SAMPLE III - JOINT WROS");
    assert_eq!(a.owners, ["Sam Q Sample III"]);
    assert_eq!(a.ending, Some(Money::from_cents(201_320)));
    let h: Vec<(&str, i64)> = a
        .holdings
        .iter()
        .map(|h| (h.name.as_str(), h.value.cents()))
        .collect();
    assert_eq!(
        h,
        [
            ("Cash", 1_320),
            ("Fidelity Money Market", 100_000),
            ("Spdr Gold Tr Gold Shs", 40_000),
            ("Example Foods Inc Com New", 60_000)
        ]
    );
    // The holdings add up to the ending value.
    assert_eq!(
        a.holdings.iter().map(|h| h.value.cents()).sum::<i64>(),
        201_320
    );
    assert_eq!(cents(&a.activity), [55_000, -55_000, 1_320, -50_000]);
    assert_eq!(a.activity[1].day, d(2026, 1, 27));
    assert!(a.activity[3].payee.starts_with("Wire Tfr To Bank"));
}
