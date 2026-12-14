use chrono::Datelike;
use fin_core::NaiveDate;

/// Parse the date formats banks actually use: 2026-10-17, 10/17/2026, 10/17/26, 17-Oct-2026,
/// Oct 17, 2026, 20261017.
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let t = s.trim();
    for f in [
        "%Y-%m-%d",
        "%m/%d/%Y",
        "%m/%d/%y",
        "%d-%b-%Y",
        "%b %d, %Y",
        "%B %d, %Y",
        "%b %d %Y",
        "%B %d %Y",
        "%Y/%m/%d",
        "%m-%d-%Y",
        "%Y%m%d",
    ] {
        if let Ok(d) = NaiveDate::parse_from_str(t, f) {
            // %Y happily reads "26" as year 0026; a two-digit year belongs to the %y format.
            if d.year() >= 1900 {
                return Some(d);
            }
        }
    }
    None
}

/// Every date written in a line of text, in order ("Due by Nov 14, 2026" gives Nov 14, 2026).
pub fn dates_in(line: &str) -> Vec<NaiveDate> {
    let toks: Vec<&str> = line.split_whitespace().collect();
    let mut out = vec![];
    let mut i = 0;
    'next: while i < toks.len() {
        // Longest first, so "Nov 14, 2026" is not read as a lone "2026".
        for n in (1..=3).rev() {
            if i + n > toks.len() {
                continue;
            }
            let s = toks[i..i + n].join(" ").replace('.', "");
            let s = s.trim_matches(|c: char| matches!(c, ',' | ';' | ':' | '(' | ')'));
            if !s.chars().any(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Some(d) = parse_date(s) {
                out.push(d);
                i += n;
                continue 'next;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn common_formats() {
        for s in [
            "2026-10-17",
            "10/17/2026",
            "10/17/26",
            "17-Oct-2026",
            "Oct 17, 2026",
            "October 17, 2026",
            "2026/10/17",
            "10-17-2026",
            "20261017",
            " 10/17/2026 ",
        ] {
            assert_eq!(parse_date(s), Some(d(2026, 10, 17)), "{s}");
        }
    }

    #[test]
    fn finds_dates_inside_a_line() {
        assert_eq!(
            dates_in("Billing period: Oct 3, 2026 to Nov 2, 2026"),
            vec![d(2026, 10, 3), d(2026, 11, 2)]
        );
        assert_eq!(dates_in("Due by 11/24/2026."), vec![d(2026, 11, 24)]);
        assert_eq!(
            dates_in("Statement Date: Nov. 14 2026"),
            vec![d(2026, 11, 14)]
        );
        assert!(dates_in("Account 1234 5678").is_empty());
    }

    #[test]
    fn rejects_garbage() {
        for s in ["", "tomorrow", "13/45/2026", "2026-02-30"] {
            assert_eq!(parse_date(s), None, "{s}");
        }
    }
}
