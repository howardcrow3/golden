//! The totals on a 1099-B (or the 1099-B part of a consolidated 1099): proceeds, cost and the
//! gain or loss, short-term and long-term. Brokers print a summary table with one row per
//! kind of sale ("Short-term transactions for which basis is reported to the IRS", "Long-term
//! ... not reported", "Total Short-term"); this reads those rows.
//!
//! A row's figures run Proceeds, Cost basis, then (depending on the broker) market discount,
//! wash sale loss disallowed, the gain or loss, and tax withheld. The gain is the figure that
//! equals proceeds less cost (plus any disallowed wash sale loss); failing that, proceeds less
//! cost.
use fin_core::Money;

/// Gains and losses in cents (a loss is negative).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GainsSummary {
    pub proceeds: i64,
    pub cost: i64,
    pub short_term: i64,
    pub long_term: i64,
}

/// "12,345.67", "$1,000.00", "-250.00", "(250.00)" in cents. Only figures with cents count, so
/// "Form 8949", "Box A" and years are not amounts.
fn cents(tok: &str) -> Option<i64> {
    let neg = tok.starts_with('(') || tok.starts_with('-');
    let t = tok
        .trim_matches(|c: char| matches!(c, '$' | '(' | ')' | '-' | ',' | ';'))
        .replace([',', '$'], "");
    let (whole, frac) = t.split_once('.')?;
    if frac.len() != 2 || whole.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let v = Money::parse(&t).ok()?.cents();
    Some(if neg { -v } else { v })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Term {
    Short,
    Long,
}

fn term_of(l: &str) -> Option<Term> {
    let l = l.to_lowercase();
    let short = l.contains("short-term") || l.contains("short term");
    let long = l.contains("long-term") || l.contains("long term");
    match (short, long) {
        (true, false) => Some(Term::Short),
        (false, true) => Some(Term::Long),
        _ => None,
    }
}

/// (proceeds, cost, gain) from one summary row's figures.
fn row(figs: &[i64]) -> Option<(i64, i64, i64)> {
    let [p, c, rest @ ..] = figs else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let base = p - c;
    let mut wanted = vec![base];
    if let Some(w) = rest.get(1) {
        wanted.push(base + w);
    }
    if let (Some(m), Some(w)) = (rest.first(), rest.get(1)) {
        wanted.push(base + m + w);
    }
    let gain = rest
        .iter()
        .copied()
        .find(|g| wanted.contains(g))
        .unwrap_or(base);
    Some((*p, *c, gain))
}

/// The 1099-B totals in `text`, or None when it has no summary rows.
pub fn summary(text: &str) -> Option<GainsSummary> {
    // Totals rows win over the rows they add up, per term.
    let mut totals: [Option<(i64, i64, i64)>; 2] = [None, None];
    let mut parts = [(0i64, 0i64, 0i64, 0usize); 2];
    for line in text.lines() {
        let Some(term) = term_of(line) else { continue };
        let figs: Vec<i64> = line.split_whitespace().filter_map(cents).collect();
        let Some((p, c, g)) = row(&figs) else {
            continue;
        };
        let i = (term == Term::Long) as usize;
        if line.trim_start().to_lowercase().starts_with("total") {
            totals[i] = Some((p, c, g));
        } else {
            let s = &mut parts[i];
            *s = (s.0 + p, s.1 + c, s.2 + g, s.3 + 1);
        }
    }
    let pick =
        |i: usize| totals[i].or((parts[i].3 > 0).then_some((parts[i].0, parts[i].1, parts[i].2)));
    let (s, l) = (pick(0), pick(1));
    if s.is_none() && l.is_none() {
        return None;
    }
    let (s, l) = (s.unwrap_or_default(), l.unwrap_or_default());
    Some(GainsSummary {
        proceeds: s.0 + l.0,
        cost: s.1 + l.1,
        short_term: s.2,
        long_term: l.2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONSOLIDATED: &str = "\
2025 TAX REPORTING STATEMENT
Form 1099-B Proceeds From Broker and Barter Exchange Transactions
Summary of Proceeds, Gains & Losses, Adjustments and Withholding
Term Form 8949 Type Proceeds Cost Basis Market Discount Wash Sale Loss Disallowed Gain/Loss Federal Income Tax Withheld
Short-term transactions for which basis is reported to the IRS 12,000.00 10,500.00 0.00 250.00 1,750.00 0.00
Short-term transactions for which basis is not reported to the IRS 1,000.00 1,400.00 0.00 0.00 -400.00 0.00
Long-term transactions for which basis is reported to the IRS 30,000.00 18,000.00 0.00 0.00 12,000.00 0.00
Long-term transactions for which basis is not reported to the IRS 0.00 0.00 0.00 0.00 0.00 0.00
Short-term transactions for which basis is reported to the IRS--Report on Form 8949, Part I, with Box A checked
";

    #[test]
    fn reads_the_summary_rows() {
        let s = summary(CONSOLIDATED).unwrap();
        assert_eq!(s.short_term, 175_000 - 40_000);
        assert_eq!(s.long_term, 1_200_000);
        assert_eq!(s.proceeds, 4_300_000);
        assert_eq!(s.cost, 2_990_000);
    }

    #[test]
    fn a_total_row_wins_over_its_parts() {
        let t = "Short-Term 1,000.00 900.00 100.00\nShort-Term 2,000.00 2,500.00 (500.00)\nTotal Short-Term 3,000.00 3,400.00 (400.00)\nTotal Long-Term $5,000.00 $4,000.00 $1,000.00\n";
        let s = summary(t).unwrap();
        assert_eq!(s.short_term, -40_000);
        assert_eq!(s.long_term, 100_000);
    }

    #[test]
    fn without_a_gain_column_it_is_proceeds_less_cost() {
        let s = summary("Long-term 5,000.00 4,000.00 0.00\n").unwrap();
        assert_eq!(s.long_term, 100_000);
    }

    #[test]
    fn nothing_to_read() {
        assert_eq!(
            summary("Short-term transactions, Box A\nForm 8949 Part I"),
            None
        );
        assert_eq!(cents("2025"), None);
        assert_eq!(cents("(1,234.50)"), Some(-123_450));
    }
}
