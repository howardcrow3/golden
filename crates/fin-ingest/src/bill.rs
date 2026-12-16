//! Reading a bill or statement's cover page from its text (a scan run through OCR, a downloaded
//! PDF): who it is from, the statement date, the due date, the amount due and the account's last
//! four digits. Label matching plus the directory in [`crate::billers`]; nothing leaves the
//! computer.
use crate::billers::{self, Sector};
use crate::dates::dates_in;
use fin_core::{Money, NaiveDate};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bill {
    /// The company's full name, or empty when it couldn't be told.
    pub biller: String,
    /// True when the name came from the built-in directory (not a guess from the top line).
    pub known: bool,
    /// "Electric", "Phone", "Credit card"... when the text says; empty otherwise.
    pub service: String,
    pub statement_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub amount_due: Option<Money>,
    pub minimum_due: Option<Money>,
    pub last4: Option<String>,
    /// From the directory: what the company is.
    pub sector: Option<Sector>,
}

const STATEMENT_LABELS: [&str; 10] = [
    "statement date",
    "statement closing date",
    "closing date",
    "bill date",
    "billing date",
    "invoice date",
    "date of bill",
    "date billed",
    "date issued",
    "issue date",
];
const DUE_LABELS: [&str; 7] = [
    "payment due date",
    "due date",
    "please pay by",
    "pay by",
    "due by",
    "amount due by",
    "payment due",
];
const PERIOD_LABELS: [&str; 7] = [
    "billing period",
    "statement period",
    "service period",
    "service from",
    "investment report",
    "for the period",
    "period ending",
];
const AMOUNT_LABELS: [&str; 8] = [
    "total amount due",
    "amount due",
    "total due",
    "new balance",
    "balance due",
    "please pay",
    "amount you owe",
    "total balance",
];
const ACCOUNT_LABELS: [&str; 7] = [
    "account number",
    "account no",
    "account #",
    "acct #",
    "acct no",
    "account ending in",
    "ending in",
];

fn amounts_in(line: &str) -> Vec<Money> {
    line.split_whitespace()
        .filter_map(|tok| {
            let t = tok
                .trim_matches(|c: char| matches!(c, '$' | '(' | ')' | ',' | ':' | ';'))
                .replace(',', "");
            let t = t.trim_end_matches('.');
            (t.contains('.') && t.chars().all(|c| c.is_ascii_digit() || c == '.'))
                .then(|| Money::parse(t).ok())
                .flatten()
        })
        .collect()
}

/// Text after `label` on its line, or the next line when nothing follows it.
fn after_label(lines: &[&str], labels: &[&str]) -> Vec<String> {
    let mut found = vec![];
    for label in labels {
        for (i, line) in lines.iter().enumerate() {
            let l = line.to_lowercase();
            if let Some(pos) = l.find(label) {
                // Lower-casing can change byte lengths for some letters; stay on a boundary.
                let mut cut = (pos + label.len()).min(line.len());
                while !line.is_char_boundary(cut) {
                    cut += 1;
                }
                let rest = line[cut..].trim();
                found.push(rest.to_string());
                if let Some(next) = lines.get(i + 1) {
                    found.push(next.trim().to_string());
                }
            }
        }
    }
    found
}

fn date_after(lines: &[&str], labels: &[&str]) -> Option<NaiveDate> {
    for label in labels {
        let near = after_label(lines, &[label]);
        // The text on the label's own line first, then the next line.
        for s in near {
            if let Some(d) = dates_in(&s).first() {
                return Some(*d);
            }
        }
    }
    None
}

/// The end of a period written without a label near the top ("January 1, 2026 - January 31,
/// 2026", as brokerage statements head each page): two dates on one line, the second a few
/// days to a few months after the first.
fn period_end(lines: &[&str]) -> Option<NaiveDate> {
    lines
        .iter()
        .take(40)
        .find_map(|l| match dates_in(l).as_slice() {
            [a, b] if (7..=200).contains(&(*b - *a).num_days()) => Some(*b),
            _ => None,
        })
}

fn amount_after(lines: &[&str], labels: &[&str]) -> Option<Money> {
    for label in labels {
        for (i, line) in lines.iter().enumerate() {
            let l = line.to_lowercase();
            let Some(pos) = l.find(label) else { continue };
            // "Minimum amount due" is not the amount due.
            if l[..pos].contains("minimum") || l[..pos].contains("past") {
                continue;
            }
            let mut cut = (pos + label.len()).min(line.len());
            while !line.is_char_boundary(cut) {
                cut += 1;
            }
            if let Some(a) = amounts_in(&line[cut..]).first() {
                return Some(*a);
            }
            if let Some(a) = lines
                .get(i + 1)
                .and_then(|n| amounts_in(n).first().copied())
            {
                return Some(a);
            }
        }
    }
    None
}

fn last4(lines: &[&str]) -> Option<String> {
    for s in after_label(lines, &ACCOUNT_LABELS) {
        // The first run of digits (spaces, dashes and masking allowed inside it).
        let run: String = s
            .chars()
            .skip_while(|c| !c.is_ascii_digit() && *c != '*' && *c != 'x' && *c != 'X')
            .take_while(|c| c.is_ascii_digit() || " -*xX".contains(*c))
            .filter(char::is_ascii_digit)
            .collect();
        if run.len() >= 4 {
            return Some(run[run.len() - 4..].to_string());
        }
    }
    None
}

/// Words that mark a line as something other than the company's name.
const NOT_A_NAME: [&str; 21] = [
    "statement",
    "report",
    "invoice",
    "bill",
    "page",
    "account",
    "amount",
    "due",
    "date",
    "total",
    "balance",
    "customer",
    "service address",
    "p.o. box",
    "po box",
    "www.",
    "http",
    "@",
    "pay",
    "summary",
    "dear",
];
/// Words a company name often ends with.
const COMPANY_WORDS: [&str; 22] = [
    "inc",
    "llc",
    "company",
    "co.",
    "corp",
    "corporation",
    "energy",
    "electric",
    "power",
    "gas",
    "water",
    "utilities",
    "utility",
    "district",
    "wireless",
    "communications",
    "telecom",
    "insurance",
    "bank",
    "credit union",
    "mutual",
    "services",
];

/// A guess at the company from the top of the page when the directory doesn't know it: the
/// first short line that reads like a name, preferring one with a company word in it.
fn name_from_header(lines: &[&str]) -> Option<String> {
    let candidates: Vec<&str> = lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(10)
        .filter(|l| {
            let low = l.to_lowercase();
            let letters = l.chars().filter(|c| c.is_alphabetic()).count();
            let digits = l.chars().filter(|c| c.is_ascii_digit()).count();
            letters >= 3
                && digits == 0
                && l.chars().count() <= 48
                && !NOT_A_NAME.iter().any(|w| low.contains(w))
        })
        .collect();
    let has_company_word = |l: &&str| {
        let low = l.to_lowercase();
        COMPANY_WORDS.iter().any(|w| {
            low.split(|c: char| !c.is_alphanumeric() && c != '.')
                .any(|t| t == *w || t.trim_end_matches('.') == w.trim_end_matches('.'))
                || (w.contains(' ') && low.contains(w))
        })
    };
    let pick = candidates
        .iter()
        .find(|l| has_company_word(l))
        .or(candidates.first())?;
    Some(tidy_name(pick))
}

/// "PUGET SOUND ENERGY, INC." → "Puget Sound Energy"; mixed-case names are kept as written.
pub fn tidy_name(s: &str) -> String {
    let mut words: Vec<String> = s
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| c == ',' || c == ';').to_string())
        .filter(|w| !w.is_empty())
        .collect();
    while let Some(last) = words.last() {
        let l = last.to_lowercase();
        if ["inc", "inc.", "llc", "l.l.c.", "corp", "corp.", "co", "co."].contains(&l.as_str())
            && words.len() > 1
        {
            words.pop();
        } else {
            break;
        }
    }
    let shouting = s.chars().any(|c| c.is_alphabetic()) && !s.chars().any(|c| c.is_lowercase());
    if !shouting {
        return words.join(" ");
    }
    words
        .iter()
        .map(|w| {
            let l = w.to_lowercase();
            if ["of", "and", "the", "for"].contains(&l.as_str()) {
                return l;
            }
            if w.chars().count() <= 3 {
                // PSE, AT&T: short words are initials and stay capitals.
                return w.clone();
            }
            let mut c = l.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn service(text: &str, sector: Option<Sector>) -> String {
    let t = text.to_lowercase();
    let checks: [(&str, &[&str]); 9] = [
        ("Credit card", &["minimum payment", "credit limit"]),
        ("Mortgage", &["mortgage", "escrow"]),
        ("Electric", &["kwh", "electric service", "electricity"]),
        ("Gas", &["therms", "natural gas", "gas service"]),
        (
            "Water",
            &[
                "water service",
                "water district",
                "water usage",
                "sewer",
                "gallons",
            ],
        ),
        ("Internet", &["internet", "broadband"]),
        ("Phone", &["wireless", "mobile", "talk & text", "data plan"]),
        ("Insurance", &["premium", "policy number", "policy period"]),
        ("Trash", &["garbage", "trash", "recycling"]),
    ];
    for (label, words) in checks {
        if words.iter().any(|w| t.contains(w)) {
            return label.to_string();
        }
    }
    match sector {
        Some(Sector::Card) => "Credit card".into(),
        Some(Sector::Phone) => "Phone".into(),
        Some(Sector::Internet) => "Internet".into(),
        Some(Sector::Insurance) => "Insurance".into(),
        _ => String::new(),
    }
}

/// Does this read like a bill (something with an amount to pay by a date)?
pub fn looks_like_bill(text: &str) -> bool {
    let t = text.to_lowercase();
    let due = DUE_LABELS.iter().any(|l| t.contains(l));
    let owed = AMOUNT_LABELS.iter().any(|l| t.contains(l));
    due && owed
}

pub fn parse_bill(text: &str) -> Bill {
    let lines: Vec<&str> = text.lines().collect();
    let found = billers::find(text);
    let (biller, known) = match found {
        Some(b) => (b.name.to_string(), true),
        None => (name_from_header(&lines).unwrap_or_default(), false),
    };
    let sector = found.map(|b| b.sector);
    // The statement date: a labelled one, else the end of the billing period.
    let statement_date = date_after(&lines, &STATEMENT_LABELS)
        .or_else(|| {
            after_label(&lines, &PERIOD_LABELS)
                .iter()
                .find_map(|s| dates_in(s).last().copied())
        })
        .or_else(|| period_end(&lines));
    Bill {
        biller,
        known,
        service: service(text, sector),
        statement_date,
        due_date: date_after(&lines, &DUE_LABELS),
        amount_due: amount_after(&lines, &AMOUNT_LABELS),
        minimum_due: amount_after(
            &lines,
            &[
                "minimum payment due",
                "minimum amount due",
                "minimum payment",
            ],
        ),
        last4: last4(&lines),
        sector,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(y, m, day)
    }

    const PSE: &str = "PSE\nPUGET SOUND ENERGY\nPO Box 91269 Bellevue WA\nAccount Number: 2200 1234 5678\nBill Date: Nov 14, 2026\nBilling period: Oct 13, 2026 to Nov 12, 2026\nElectric service 712 kWh\nAmount Due $142.37\nDue Date 12/05/2026\nPay online at pse.com";

    #[test]
    fn reads_a_utility_bill() {
        let b = parse_bill(PSE);
        assert_eq!(b.biller, "Puget Sound Energy");
        assert!(b.known);
        assert_eq!(b.service, "Electric");
        assert_eq!(b.statement_date, d(2026, 11, 14));
        assert_eq!(b.due_date, d(2026, 12, 5));
        assert_eq!(b.amount_due, Some(Money::from_cents(14_237)));
        assert_eq!(b.last4.as_deref(), Some("5678"));
        assert_eq!(b.sector, Some(Sector::Utility));
        assert!(looks_like_bill(PSE));
    }

    #[test]
    fn a_card_statement_has_a_new_balance_and_a_minimum() {
        let t = "Capital One\nVenture Card ending in 4821\nStatement Closing Date 11/20/2026\nNew Balance $2,413.09\nMinimum Payment Due $35.00\nPayment Due Date Dec 15, 2026\nCredit Limit $10,000.00";
        let b = parse_bill(t);
        assert_eq!(b.biller, "Capital One");
        assert_eq!(b.service, "Credit card");
        assert_eq!(b.statement_date, d(2026, 11, 20));
        assert_eq!(b.due_date, d(2026, 12, 15));
        assert_eq!(b.amount_due, Some(Money::from_cents(241_309)));
        assert_eq!(b.minimum_due, Some(Money::from_cents(3_500)));
    }

    #[test]
    fn an_unknown_company_is_named_from_the_top_of_the_page() {
        let t = "Statement\nCASCADE WATER DISTRICT\n123 Main St\nAccount # 00-4471\nService period 10/01/2026 - 10/31/2026\nTotal amount due\n$61.20\nPlease pay by 11/20/2026";
        let b = parse_bill(t);
        assert_eq!(b.biller, "Cascade Water District");
        assert!(!b.known);
        assert_eq!(b.statement_date, d(2026, 10, 31));
        assert_eq!(b.amount_due, Some(Money::from_cents(6_120)));
        assert_eq!(b.last4.as_deref(), Some("4471"));
        assert_eq!(b.service, "Water");
    }

    #[test]
    fn minimum_and_past_due_are_not_the_amount_due() {
        let t =
            "Minimum amount due 25.00\nPast amount due 0.00\nAmount due 300.00\nDue date 1/2/2027";
        assert_eq!(parse_bill(t).amount_due, Some(Money::from_cents(30_000)));
    }

    #[test]
    fn a_brokerage_statement_is_dated_by_the_end_of_its_period() {
        let t = "INVESTMENT REPORT\nJanuary 1, 2026 - January 31, 2026\nFidelity Brokerage Services\nAccount Number: X12-341094\nYour Portfolio Value: $12,345.67";
        let b = parse_bill(t);
        assert_eq!(b.biller, "Fidelity");
        assert_eq!(b.statement_date, d(2026, 1, 31));
        assert_eq!(b.last4.as_deref(), Some("1094"));
        // No label at all: two dates a month apart on one line.
        let t = "Some Brokerage\n01/01/2026 to 01/31/2026\nAccount 5555-2388";
        assert_eq!(parse_bill(t).statement_date, d(2026, 1, 31));
        // A report title is never the company.
        let t = "Investment Report\nAccount 5555-2388";
        assert_eq!(parse_bill(t).biller, "");
    }

    #[test]
    fn tidies_names() {
        assert_eq!(tidy_name("PUGET SOUND ENERGY, INC."), "Puget Sound Energy");
        assert_eq!(tidy_name("Acme Water Co."), "Acme Water");
        assert_eq!(tidy_name("CITY OF SEATTLE"), "City of Seattle");
        assert_eq!(tidy_name("eBay Payments LLC"), "eBay Payments");
    }

    #[test]
    fn receipts_and_blank_text_are_not_bills() {
        assert!(!looks_like_bill("TRADER JOE'S\nSubtotal 4.00\nTotal 4.00"));
        assert!(!looks_like_bill(""));
        assert_eq!(parse_bill(""), Bill::default());
    }
}
