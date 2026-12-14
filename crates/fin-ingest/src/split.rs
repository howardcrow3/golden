//! Telling where one document ends and the next begins in a stack of pages scanned in one go
//! (a month of bills through the feeder), from each page's text. Then cutting the PDF into one
//! file per document.
//!
//! A page starts a new document when it says it is page 1, or when it names a different
//! company, account or statement date from the document so far, or when it is a second cover
//! page (amount due and due date) for the same company. A page that names nothing (the back of
//! a page, a list of transactions) stays with the document before it.
use crate::bill::{looks_like_bill, parse_bill};
use std::ops::Range;

/// What a page says about which document it belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Identity {
    company: String,
    last4: Option<String>,
    statement_date: Option<chrono::NaiveDate>,
    /// "Page 1 of 3" (Some(1)), "Page 2 of 3" (Some(2)).
    page_no: Option<u32>,
    cover: bool,
}

/// "page 2 of 3", "page 2/3", "pg. 2 of 3" → 2.
fn page_number(text: &str) -> Option<u32> {
    let t = text.to_lowercase();
    for key in ["page ", "pg. ", "pg "] {
        let mut from = 0;
        while let Some(p) = t[from..].find(key) {
            let at = from + p + key.len();
            let rest = &t[at..];
            let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = rest[n.len()..].trim_start();
            if !n.is_empty() && (after.starts_with("of ") || after.starts_with('/')) {
                if let Ok(v) = n.parse() {
                    return Some(v);
                }
            }
            from = at;
        }
    }
    None
}

fn identity(text: &str) -> Identity {
    // The company and dates come from the top of the page, where letterheads are.
    let head: String = text.lines().take(25).collect::<Vec<_>>().join("\n");
    let b = parse_bill(&head);
    Identity {
        company: if b.known {
            b.biller.to_lowercase()
        } else {
            String::new()
        },
        last4: b.last4,
        statement_date: b.statement_date,
        page_no: page_number(text),
        cover: looks_like_bill(text),
    }
}

/// Group pages (by their text, in order) into documents. Every page is in exactly one group,
/// and the groups are in order.
pub fn split_pages(pages: &[String]) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = vec![];
    let mut current = Identity::default();
    for (i, text) in pages.iter().enumerate() {
        let id = identity(text);
        let starts = if i == 0 || id.page_no == Some(1) {
            true
        } else if id.page_no.is_some_and(|n| n > 1) {
            false
        } else {
            let differs = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
            let other_company = differs(&id.company, &current.company);
            let other_account = matches!((&id.last4, &current.last4), (Some(a), Some(b)) if a != b);
            let other_date =
                matches!((id.statement_date, current.statement_date), (Some(a), Some(b)) if a != b);
            let second_cover = id.cover && current.cover && (id.company == current.company);
            other_company
                || other_account
                || other_date
                || (second_cover && id.statement_date.is_some())
        };
        if starts {
            groups.push(i..i + 1);
            current = id;
        } else {
            if let Some(g) = groups.last_mut() {
                g.end = i + 1;
            }
            // Fill in what the first page didn't say.
            if current.company.is_empty() {
                current.company = id.company;
            }
            if current.last4.is_none() {
                current.last4 = id.last4;
            }
            if current.statement_date.is_none() {
                current.statement_date = id.statement_date;
            }
            current.cover |= id.cover;
        }
    }
    groups
}

/// The pages of `pdf` in `range` (counting from 0) as a PDF of their own.
pub fn pdf_pages(pdf: &[u8], range: Range<usize>) -> Result<Vec<u8>, String> {
    crate::no_panic(|| -> Result<Vec<u8>, String> {
        let mut doc = lopdf::Document::load_mem(pdf).map_err(|e| e.to_string())?;
        let total = doc.get_pages().len();
        if range.start >= range.end || range.end > total {
            return Err("Those pages aren't in the file.".into());
        }
        let drop: Vec<u32> = (1..=total as u32)
            .filter(|n| !range.contains(&((*n - 1) as usize)))
            .collect();
        doc.delete_pages(&drop);
        doc.prune_objects();
        let mut out = vec![];
        doc.save_to(&mut out).map_err(|e| e.to_string())?;
        Ok(out)
    })
    .unwrap_or_else(|| Err("That PDF couldn't be read.".into()))
}

/// The text layer of each page of a PDF (empty strings for scanned pages).
pub fn page_texts(pdf: &[u8]) -> Vec<String> {
    crate::no_panic(|| {
        let Ok(doc) = lopdf::Document::load_mem(pdf) else {
            return vec![];
        };
        let n = doc.get_pages().len() as u32;
        (1..=n)
            .map(|p| doc.extract_text(&[p]).unwrap_or_default())
            .collect()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    const PSE: &str = "PUGET SOUND ENERGY\nAccount Number: 2200 1234 5678\nBill Date: Nov 14, 2026\nAmount Due $142.37\nDue Date 12/05/2026";
    const VERIZON: &str = "Verizon\nAccount number 555-0001-0042\nBill date Nov 9, 2026\nTotal amount due $88.10\nPay by Dec 5, 2026";
    const CHASE_1: &str = "JPMorgan Chase Bank\nChecking statement Page 1 of 2\nAccount number 000123454821\nStatement period 10/01/2026 - 10/31/2026";
    const CHASE_2: &str = "Page 2 of 2\n10/20 CAFE 4.00 100.00";

    #[test]
    fn a_stack_of_bills_and_statements_is_cut_where_each_one_starts() {
        let pages = s(&[
            PSE,
            "Usage history\nkWh by month",
            VERIZON,
            CHASE_1,
            CHASE_2,
        ]);
        assert_eq!(split_pages(&pages), vec![0..2, 2..3, 3..5]);
    }

    #[test]
    fn two_months_of_the_same_bill_are_two_documents() {
        let oct = PSE
            .replace("Nov 14, 2026", "Oct 14, 2026")
            .replace("12/05/2026", "11/05/2026");
        assert_eq!(split_pages(&s(&[&oct, PSE])), vec![0..1, 1..2]);
    }

    #[test]
    fn page_numbers_win_over_everything_else() {
        // Page 2 mentions another company (an insert), but says it is page 2.
        let p2 = "Page 2 of 2\nPay with your Capital One card";
        assert_eq!(split_pages(&s(&[CHASE_1, p2])), vec![0..2]);
        assert_eq!(page_number("PAGE 3/4"), Some(3));
        assert_eq!(page_number("pg. 1 of 9"), Some(1));
        assert_eq!(page_number("this page intentionally"), None);
    }

    #[test]
    fn blank_and_unreadable_pages_stay_with_the_one_before() {
        assert_eq!(
            split_pages(&s(&[PSE, "", "  ", VERIZON, ""])),
            vec![0..3, 3..5]
        );
        assert!(split_pages(&[]).is_empty());
    }

    #[test]
    fn pages_are_cut_into_their_own_pdf() {
        let jpeg = |tag: u8| {
            let mut b = vec![
                0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x10, 0x00, 0x10,
            ];
            b.extend_from_slice(&[0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xFF, 0xD9, tag]);
            b
        };
        let pages: Vec<Vec<u8>> = (1..=4).map(jpeg).collect();
        let pdf = crate::scan_pdf::jpegs_to_pdf(&pages).unwrap();
        let part = pdf_pages(&pdf, 1..3).unwrap();
        assert_eq!(crate::scan::page_pictures(&part), pages[1..3].to_vec());
        assert!(pdf_pages(&pdf, 3..9).is_err());
        assert_eq!(crate::scan::pictures_by_page(&pdf).len(), 4);
    }
}
