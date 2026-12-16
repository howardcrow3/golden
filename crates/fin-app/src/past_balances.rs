//! Past net worth the person types or pastes in, for the years before their statements begin.
//!
//! Each entry is one month-end total. A recorded month takes the place of the figure rebuilt
//! from the ledger in the net worth history, and is marked as recorded.
use crate::App;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

const KEY: &str = "past_balances";
const MAX_ENTRIES: usize = 1200;
const MAX_CENTS: i64 = 10_000_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PastBalance {
    /// YYYY-MM
    pub month: String,
    pub net_worth_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PastImport {
    pub added: usize,
    pub replaced: usize,
    /// Lines that could not be read, with the reason, in the person's words.
    pub problems: Vec<String>,
    pub entries: Vec<PastBalance>,
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn month_name(t: &str) -> Option<u32> {
    let t = t.trim_end_matches('.').to_ascii_lowercase();
    if t.len() < 3 {
        return None;
    }
    MONTHS
        .iter()
        .position(|m| t.starts_with(m))
        .map(|i| i as u32 + 1)
}

fn ym(y: i32, m: u32) -> Option<(i32, u32)> {
    ((1900..=2200).contains(&y) && (1..=12).contains(&m)).then_some((y, m))
}

/// Reads the date at the start of a line; returns (year, month) and the rest of the line.
fn take_date(line: &str) -> Option<((i32, u32), &str)> {
    let line = line.trim().trim_start_matches('"');
    let end = line.find(['\t', ',', ';', ' ', '"']).unwrap_or(line.len());
    let (first, rest) = line.split_at(end);
    // "Jun 2019" or "June, 2019"
    if let Some(m) = month_name(first) {
        let rest = rest.trim_start_matches([' ', ',', '\t', '"']);
        let yend = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let y: i32 = rest[..yend].parse().ok()?;
        return ym(y, m).map(|d| (d, &rest[yend..]));
    }
    let parts: Vec<&str> = first.split(['-', '/', '.']).collect();
    let d = match parts.as_slice() {
        [y, m] if y.len() == 4 => ym(y.parse().ok()?, m.parse().ok()?),
        [y, m, _] if y.len() == 4 => ym(y.parse().ok()?, m.parse().ok()?),
        [m, y] if y.len() == 4 => ym(y.parse().ok()?, m.parse().ok()?),
        [m, _, y] if y.len() == 4 => ym(y.parse().ok()?, m.parse().ok()?),
        _ => None,
    }?;
    Some((d, rest))
}

/// "$1,234.56", "-1234", "(1,234)" or "1 234" as cents.
fn take_amount(s: &str) -> Option<i64> {
    let t: String = s
        .chars()
        .filter(|c| !matches!(c, '$' | ',' | ' ' | '\t' | ';' | '"' | '\''))
        .collect();
    let (neg, t) = if let Some(x) = t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        (true, x.to_string())
    } else if let Some(x) = t.strip_prefix('-') {
        (true, x.to_string())
    } else {
        (false, t)
    };
    if t.is_empty()
        || !t.chars().all(|c| c.is_ascii_digit() || c == '.')
        || t.matches('.').count() > 1
    {
        return None;
    }
    let (whole, frac) = t.split_once('.').unwrap_or((&t, ""));
    if frac.len() > 2 {
        return None;
    }
    let cents =
        whole.parse::<i64>().ok()?.checked_mul(100)? + format!("{frac:0<2}").parse::<i64>().ok()?;
    (cents <= MAX_CENTS).then_some(if neg { -cents } else { cents })
}

/// Reads pasted lines: a month (2019-06, 6/2019, 6/30/2019, Jun 2019) then an amount.
/// A first line that is a header is skipped. Months after `today` are refused.
pub fn parse(text: &str, today: NaiveDate) -> (Vec<PastBalance>, Vec<String>) {
    let mut out: Vec<PastBalance> = vec![];
    let mut problems = vec![];
    let now = (today.year(), today.month());
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let Some(((y, m), rest)) = take_date(line) else {
            if i > 0 || line.chars().any(|c| c.is_ascii_digit()) {
                problems.push(format!(
                    "Line {}: no month found in \"{}\".",
                    i + 1,
                    line.chars().take(40).collect::<String>()
                ));
            }
            continue;
        };
        if (y, m) > now {
            problems.push(format!("Line {}: {y}-{m:02} is in the future.", i + 1));
            continue;
        }
        let Some(cents) = take_amount(rest) else {
            problems.push(format!("Line {}: no amount found after the month.", i + 1));
            continue;
        };
        let month = format!("{y}-{m:02}");
        out.retain(|b| b.month != month);
        out.push(PastBalance {
            month,
            net_worth_cents: cents,
        });
    }
    out.sort_by(|a, b| a.month.cmp(&b.month));
    (out, problems)
}

impl App {
    /// Recorded month-end net worth, oldest first.
    pub fn past_balances(&self) -> Result<Vec<PastBalance>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
            None => Ok(vec![]),
        }
    }

    fn save_past(&self, mut list: Vec<PastBalance>) -> Result<(), String> {
        list.sort_by(|a, b| a.month.cmp(&b.month));
        if list.len() > MAX_ENTRIES {
            return Err(format!("Keep at most {MAX_ENTRIES} months."));
        }
        let s = serde_json::to_string(&list).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &s).map_err(|e| e.to_string())
    }

    /// Adds pasted months, replacing any month already recorded.
    pub fn import_past_balances(&self, text: &str) -> Result<PastImport, String> {
        let (new, problems) = parse(text, (self.clock)());
        let mut list = self.past_balances()?;
        let (mut added, mut replaced) = (0, 0);
        for b in new {
            if let Some(old) = list.iter_mut().find(|x| x.month == b.month) {
                *old = b;
                replaced += 1;
            } else {
                list.push(b);
                added += 1;
            }
        }
        self.save_past(list)?;
        Ok(PastImport {
            added,
            replaced,
            problems,
            entries: self.past_balances()?,
        })
    }

    pub fn remove_past_balance(&self, month: &str) -> Result<Vec<PastBalance>, String> {
        let mut list = self.past_balances()?;
        list.retain(|b| b.month != month);
        self.save_past(list)?;
        self.past_balances()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
    }

    #[test]
    fn reads_the_usual_ways_of_writing_a_month_and_an_amount() {
        let (v, p) = parse(
            "Month,Net worth\n2019-06,150000\n7/2019\t$151,200.50\n8/31/2019, \"152,000\"\nSep 2019 153000\nOctober, 2019;(1,000)\n2019-11-30 -5\n",
            d(),
        );
        assert!(p.is_empty(), "{p:?}");
        assert_eq!(
            v.iter()
                .map(|b| (b.month.as_str(), b.net_worth_cents))
                .collect::<Vec<_>>(),
            vec![
                ("2019-06", 15_000_000),
                ("2019-07", 15_120_050),
                ("2019-08", 15_200_000),
                ("2019-09", 15_300_000),
                ("2019-10", -100_000),
                ("2019-11", -500),
            ]
        );
    }

    #[test]
    fn explains_lines_it_cannot_read_and_refuses_future_months() {
        let (v, p) = parse("2019-06 100\nhello 5\n2027-01 5\n2019-07 abc\n", d());
        assert_eq!(v.len(), 1);
        assert_eq!(p.len(), 3);
        assert!(p[0].starts_with("Line 2"));
        assert!(p[1].contains("future"));
        assert!(p[2].contains("no amount"));
    }

    #[test]
    fn the_last_line_for_a_month_wins() {
        let (v, _) = parse("2020-01 1\n2020-01 2\n", d());
        assert_eq!(
            v,
            vec![PastBalance {
                month: "2020-01".into(),
                net_worth_cents: 200
            }]
        );
    }
}
