//! A mortgage statement's numbers. US servicers follow the periodic-statement rule (Reg Z
//! 1026.41), so most print the same things under similar labels: the outstanding principal,
//! the interest rate (and the date it may change), the payment broken into principal, interest,
//! escrow and mortgage insurance, the maturity date, and often the original amount and the
//! year-to-date interest and taxes. This reads whichever of them are there; anything it can't
//! find stays empty for the person to type.
use crate::dates::dates_in;
use fin_core::{Datelike, Money, NaiveDate};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MortgageStatement {
    /// The servicer, when it is one Golden knows.
    pub lender: Option<String>,
    pub loan_last4: Option<String>,
    pub statement_date: Option<NaiveDate>,
    pub balance_cents: Option<i64>,
    pub apr_bp: Option<i64>,
    /// "Interest rate (until 03/01/2028)": an adjustable rate's next change.
    pub rate_until: Option<NaiveDate>,
    pub principal_cents: Option<i64>,
    pub interest_cents: Option<i64>,
    pub escrow_cents: Option<i64>,
    pub pmi_cents: Option<i64>,
    /// The regular monthly payment (principal, interest, escrow and PMI; no fees).
    pub regular_payment_cents: Option<i64>,
    pub original_cents: Option<i64>,
    pub first_payment: Option<NaiveDate>,
    pub maturity: Option<NaiveDate>,
    pub ytd_interest_cents: Option<i64>,
    pub ytd_taxes_cents: Option<i64>,
    pub ytd_insurance_cents: Option<i64>,
    pub property_address: Option<String>,
}

impl MortgageStatement {
    /// Principal and interest a month: as printed, else the regular payment less escrow and PMI.
    pub fn principal_and_interest(&self) -> Option<i64> {
        match (self.principal_cents, self.interest_cents) {
            (Some(p), Some(i)) => Some(p + i),
            _ => self
                .regular_payment_cents
                .map(|r| r - self.escrow_cents.unwrap_or(0) - self.pmi_cents.unwrap_or(0)),
        }
    }

    /// How many of the main numbers were found.
    pub fn found(&self) -> usize {
        [
            self.balance_cents.is_some(),
            self.apr_bp.is_some(),
            self.principal_and_interest().is_some(),
            self.escrow_cents.is_some(),
            self.maturity.is_some(),
            self.original_cents.is_some(),
        ]
        .iter()
        .filter(|x| **x)
        .count()
    }
}

/// Whether the text reads like a mortgage statement.
pub fn looks_like_mortgage(text: &str) -> bool {
    let t = text.to_lowercase();
    let hits = [
        "mortgage",
        "escrow",
        "principal balance",
        "outstanding principal",
        "maturity date",
        "unpaid principal",
        "loan number",
    ]
    .iter()
    .filter(|w| t.contains(*w))
    .count();
    hits >= 2
}

/// Dollar amounts on a line: "$1,234.56", "1,234.56". Only figures with cents count.
fn amounts(line: &str) -> Vec<i64> {
    line.split_whitespace()
        .filter_map(|tok| {
            let t = tok
                .trim_matches(|c: char| matches!(c, '$' | '(' | ')' | ',' | ';' | ':' | '*'))
                .replace([',', '$'], "");
            let (w, f) = t.split_once('.')?;
            if f.len() != 2 || w.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == '.') {
                return None;
            }
            Money::parse(&t).ok().map(|m| m.cents())
        })
        .collect()
}

/// The first percent on a line ("6.500%", "6.5 %"), in hundredths of a percent.
fn percent(line: &str) -> Option<i64> {
    let l = line.replace("% ", "%").replace(" %", "%");
    for tok in l.split_whitespace() {
        let tok = tok.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ':'));
        if let Some(n) = tok.strip_suffix('%') {
            if let Ok(v) = n.parse::<f64>() {
                if (0.0..=30.0).contains(&v) {
                    return Some((v * 100.0).round() as i64);
                }
            }
        }
    }
    None
}

/// The amount after a label: on the same line after the label, else the next line's first.
fn amount_after(lines: &[&str], i: usize, label_end: usize) -> Option<i64> {
    let rest = lines[i].get(label_end..).unwrap_or("");
    amounts(rest)
        .into_iter()
        .next()
        .or_else(|| lines.get(i + 1).and_then(|l| amounts(l).into_iter().next()))
}

fn find_label(lower: &str, labels: &[&str]) -> Option<usize> {
    labels
        .iter()
        .filter_map(|l| lower.find(l).map(|p| p + l.len()))
        .min()
}

/// Reads a mortgage statement's text.
pub fn read(text: &str) -> MortgageStatement {
    let mut s = MortgageStatement {
        lender: crate::billers::find(text).map(|b| b.name.to_string()),
        ..Default::default()
    };
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let set = |slot: &mut Option<i64>, v: Option<i64>| {
        if slot.is_none() {
            *slot = v.filter(|c| *c > 0);
        }
    };
    for (i, line) in lines.iter().enumerate() {
        let lower = line.to_lowercase();
        // Year-to-date lines name interest and taxes too, so they go first.
        let ytd = lower.contains("year to date")
            || lower.contains("year-to-date")
            || lower.contains("ytd");
        if ytd {
            if let Some(e) = find_label(&lower, &["interest"]) {
                set(&mut s.ytd_interest_cents, amount_after(&lines, i, e));
            } else if let Some(e) = find_label(&lower, &["taxes", "property tax"]) {
                set(&mut s.ytd_taxes_cents, amount_after(&lines, i, e));
            } else if let Some(e) = find_label(&lower, &["insurance"]) {
                set(&mut s.ytd_insurance_cents, amount_after(&lines, i, e));
            }
            continue;
        }
        if lower.contains("paid since") || lower.contains("paid last month") {
            continue;
        }
        if let Some(e) = find_label(
            &lower,
            &[
                "outstanding principal",
                "unpaid principal balance",
                "principal balance",
                "current principal",
                "remaining principal",
            ],
        ) {
            set(&mut s.balance_cents, amount_after(&lines, i, e));
            continue;
        }
        if let Some(e) = find_label(
            &lower,
            &[
                "original loan amount",
                "original principal",
                "original balance",
                "original amount",
            ],
        ) {
            set(&mut s.original_cents, amount_after(&lines, i, e));
            continue;
        }
        if lower.contains("interest rate") {
            if s.apr_bp.is_none() {
                s.apr_bp = percent(line).or_else(|| lines.get(i + 1).and_then(|l| percent(l)));
            }
            if lower.contains("until") {
                s.rate_until = s.rate_until.or_else(|| dates_in(line).into_iter().next());
            }
            continue;
        }
        if lower.contains("maturity date") {
            s.maturity = s
                .maturity
                .or_else(|| dates_in(line).into_iter().next())
                .or_else(|| {
                    lines
                        .get(i + 1)
                        .and_then(|l| dates_in(l).into_iter().next())
                });
            continue;
        }
        if lower.contains("first payment") {
            s.first_payment = s
                .first_payment
                .or_else(|| dates_in(line).into_iter().next());
            continue;
        }
        if lower.contains("statement date") {
            s.statement_date = s
                .statement_date
                .or_else(|| dates_in(line).into_iter().next())
                .or_else(|| {
                    lines
                        .get(i + 1)
                        .and_then(|l| dates_in(l).into_iter().next())
                });
            continue;
        }
        if lower.contains("loan number") || lower.contains("account number") {
            if s.loan_last4.is_none() {
                let digits: String = line.chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() >= 4 {
                    s.loan_last4 = Some(digits[digits.len() - 4..].to_string());
                }
            }
            continue;
        }
        if lower.contains("property address") {
            let rest = line[lower.find("property address").unwrap_or(0) + 16..]
                .trim_matches(|c: char| c == ':' || c.is_whitespace());
            let addr = if rest.is_empty() {
                lines.get(i + 1).copied().unwrap_or("")
            } else {
                rest
            };
            if !addr.is_empty() && s.property_address.is_none() {
                s.property_address = Some(addr.chars().take(120).collect());
            }
            continue;
        }
        // The payment breakdown ("Explanation of Amount Due").
        if let Some(e) = find_label(
            &lower,
            &[
                "regular monthly payment",
                "monthly payment amount",
                "regular payment",
            ],
        ) {
            set(&mut s.regular_payment_cents, amount_after(&lines, i, e));
            continue;
        }
        if let Some(e) = find_label(&lower, &["mortgage insurance", "pmi"]) {
            set(&mut s.pmi_cents, amount_after(&lines, i, e));
            continue;
        }
        if let Some(e) = find_label(
            &lower,
            &[
                "escrow (for taxes and insurance)",
                "escrow payment",
                "escrow amount",
                "escrow",
            ],
        ) {
            if !lower.contains("balance")
                && !lower.contains("shortage")
                && !lower.contains("disbursement")
            {
                set(&mut s.escrow_cents, amount_after(&lines, i, e));
            }
            continue;
        }
        if lower.starts_with("principal") && !lower.contains("balance") {
            set(
                &mut s.principal_cents,
                amount_after(&lines, i, "principal".len()),
            );
            continue;
        }
        if lower.starts_with("interest") && !lower.contains("rate") {
            set(
                &mut s.interest_cents,
                amount_after(&lines, i, "interest".len()),
            );
            continue;
        }
    }
    s
}

/// Months from the first payment through maturity: the loan's term.
pub fn term_months(first: NaiveDate, maturity: NaiveDate) -> Option<i64> {
    let m = (maturity.year() as i64 - first.year() as i64) * 12 + maturity.month() as i64
        - first.month() as i64
        + 1;
    (1..=600).contains(&m).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up statement laid out the way the periodic-statement rule asks.
    const SAMPLE: &str = "Lakeside Home Loans
Mortgage Statement
Statement Date: 12/01/2026
Loan Number: 0012345678
Property Address: 12 Example Lane, Springfield
Payment Due Date 01/01/2027
Amount Due $2,571.21
Account Information
Outstanding Principal $280,833.25
Interest Rate (Until 01/01/2029) 6.500%
Prepayment Penalty No
Maturity Date 12/01/2051
Original Loan Amount $300,000.00
Explanation of Amount Due
Principal $375.03
Interest $1,521.18
Escrow (for Taxes and Insurance) $550.00
Mortgage Insurance $125.00
Regular Monthly Payment $2,571.21
Total Fees Charged $0.00
Past Payments Breakdown
Paid Since Last Statement Paid Year to Date
Year to Date Interest $18,390.10
Year to Date Taxes $4,800.00
Year to Date Insurance $1,800.00
";

    #[test]
    fn reads_the_numbers() {
        assert!(looks_like_mortgage(SAMPLE));
        let s = read(SAMPLE);
        assert_eq!(s.balance_cents, Some(28_083_325));
        assert_eq!(s.apr_bp, Some(650));
        assert_eq!(s.rate_until, NaiveDate::from_ymd_opt(2029, 1, 1));
        assert_eq!(s.principal_cents, Some(37_503));
        assert_eq!(s.interest_cents, Some(152_118));
        assert_eq!(s.principal_and_interest(), Some(189_621));
        assert_eq!(s.escrow_cents, Some(55_000));
        assert_eq!(s.pmi_cents, Some(12_500));
        assert_eq!(s.regular_payment_cents, Some(257_121));
        assert_eq!(s.original_cents, Some(30_000_000));
        assert_eq!(s.maturity, NaiveDate::from_ymd_opt(2051, 12, 1));
        assert_eq!(s.statement_date, NaiveDate::from_ymd_opt(2026, 12, 1));
        assert_eq!(s.loan_last4.as_deref(), Some("5678"));
        assert_eq!(s.ytd_interest_cents, Some(1_839_010));
        assert_eq!(s.ytd_taxes_cents, Some(480_000));
        assert_eq!(s.ytd_insurance_cents, Some(180_000));
        assert_eq!(
            s.property_address.as_deref(),
            Some("12 Example Lane, Springfield")
        );
        assert_eq!(s.found(), 6);
    }

    #[test]
    fn principal_and_interest_from_the_regular_payment() {
        let s = read("Mortgage\nEscrow $400.00\nRegular Monthly Payment $2,000.00\nPrincipal Balance $150,000.00\n");
        assert_eq!(s.principal_and_interest(), Some(160_000));
        assert_eq!(s.balance_cents, Some(15_000_000));
    }

    #[test]
    fn labels_with_amounts_on_the_next_line() {
        let s = read("Unpaid Principal Balance\n$99,500.00\nInterest Rate\n4.25%\nMaturity Date\n06/01/2040\n");
        assert_eq!(s.balance_cents, Some(9_950_000));
        assert_eq!(s.apr_bp, Some(425));
        assert_eq!(s.maturity, NaiveDate::from_ymd_opt(2040, 6, 1));
    }

    #[test]
    fn not_a_mortgage() {
        assert!(!looks_like_mortgage(
            "Electric bill\nkWh used 450\nAmount due $120.00"
        ));
        assert_eq!(read("Nothing here").found(), 0);
    }

    #[test]
    fn term_from_first_payment_and_maturity() {
        let f = NaiveDate::from_ymd_opt(2022, 1, 1).unwrap();
        let m = NaiveDate::from_ymd_opt(2051, 12, 1).unwrap();
        assert_eq!(term_months(f, m), Some(360));
    }
}
