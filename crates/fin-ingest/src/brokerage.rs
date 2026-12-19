//! Investment statements (brokerage, IRA, HSA, 529) read from their text: which accounts the
//! statement covers, who holds them, what each was worth at the start and end of the period,
//! what it held, and its activity (trades, dividends, deposits, withdrawals).
//!
//! Brokers lay statements out alike: a header with the period, then for each account a summary
//! ("Account # Z12-345678", the registration "JANE DOE - ROTH IRA", beginning and ending value),
//! a holdings table and an activity list split into sections. One statement often covers several
//! accounts (Fidelity's combined Investment Report), so each "Account #" line that names a new
//! number starts the next account. No database here: the app decides what to create.
use crate::dates::dates_in;
use crate::holdings::AssetKind;
use crate::ParsedTxn;
use chrono::{Datelike, NaiveDate};
use fin_core::Money;

/// What kind of account a registration line describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountType {
    Individual,
    Joint,
    TraditionalIra,
    RothIra,
    RolloverIra,
    SepIra,
    SimpleIra,
    InheritedIra,
    Hsa,
    College529,
    Custodial,
    Trust,
    Workplace,
    Other,
}

impl AccountType {
    /// How Golden shows it ("Roth IRA").
    pub fn label(self) -> &'static str {
        match self {
            AccountType::Individual => "Brokerage",
            AccountType::Joint => "Joint brokerage",
            AccountType::TraditionalIra => "Traditional IRA",
            AccountType::RothIra => "Roth IRA",
            AccountType::RolloverIra => "Rollover IRA",
            AccountType::SepIra => "SEP IRA",
            AccountType::SimpleIra => "SIMPLE IRA",
            AccountType::InheritedIra => "Inherited IRA",
            AccountType::Hsa => "HSA",
            AccountType::College529 => "529 college savings",
            AccountType::Custodial => "Custodial account",
            AccountType::Trust => "Trust account",
            AccountType::Workplace => "Workplace retirement",
            AccountType::Other => "Investment account",
        }
    }

    /// Retirement accounts (taxed on the way out, or Roth).
    pub fn is_retirement(self) -> bool {
        matches!(
            self,
            AccountType::TraditionalIra
                | AccountType::RothIra
                | AccountType::RolloverIra
                | AccountType::SepIra
                | AccountType::SimpleIra
                | AccountType::InheritedIra
                | AccountType::Workplace
        )
    }
}

/// One holding as the statement lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct StatementHolding {
    pub name: String,
    pub symbol: Option<String>,
    pub quantity: Option<f64>,
    pub price_cents: Option<i64>,
    pub value: Money,
    pub kind: AssetKind,
    /// An individual company rather than a fund.
    pub single_stock: bool,
}

/// One account inside a statement.
#[derive(Debug, Clone, PartialEq)]
pub struct InvestmentAccount {
    /// The number as printed, often masked ("Z12-345678", "XXXX-5678").
    pub number: String,
    /// Its last four digits.
    pub last4: String,
    /// The registration line as printed ("JANE DOE - ROTH IRA"), when found.
    pub registration: String,
    pub kind: AccountType,
    /// Account holders named on the registration, in title case ("Jane Doe").
    pub owners: Vec<String>,
    /// For a custodial (UTMA/UGMA) account or a 529: the child it is for.
    pub minor: Option<String>,
    /// Beneficiaries the statement lists.
    pub beneficiaries: Vec<String>,
    pub beginning: Option<Money>,
    pub ending: Option<Money>,
    pub holdings: Vec<StatementHolding>,
    pub activity: Vec<ParsedTxn>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InvestmentStatement {
    /// The broker ("Fidelity"), or empty when the text doesn't say.
    pub institution: String,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub accounts: Vec<InvestmentAccount>,
}

/// A plain number with any count of decimals ("100.000", "$230.0000", "1,234"), and whether it
/// carried a dollar sign. Signs and parentheses are kept as a negative number.
fn number(tok: &str) -> Option<(f64, bool, usize)> {
    let mut t = tok.trim().trim_end_matches(['*', ',', ';']);
    let mut neg = false;
    if t.starts_with('(') && t.ends_with(')') && t.len() > 2 {
        neg = true;
        t = &t[1..t.len() - 1];
    }
    if let Some(r) = t.strip_prefix('-') {
        neg = true;
        t = r;
    } else if let Some(r) = t.strip_prefix('+') {
        t = r;
    }
    let dollar = t.starts_with('$');
    let mut t = t.strip_prefix('$').unwrap_or(t);
    if let Some(r) = t.strip_prefix('-') {
        neg = true;
        t = r;
    }
    if t.is_empty() || !t.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        return None;
    }
    if !t
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b',' || b == b'.')
    {
        return None;
    }
    if t.matches('.').count() > 1 {
        return None;
    }
    let decimals = t.split_once('.').map_or(0, |(_, f)| f.len());
    let v: f64 = t.replace(',', "").parse().ok()?;
    Some((if neg { -v } else { v }, dollar, decimals))
}

/// A money amount: two decimals ("$1,234.56", "-$20.00", "(5.00)").
fn money(tok: &str) -> Option<i64> {
    let (v, _, d) = number(tok)?;
    (d == 2).then(|| (v * 100.0).round() as i64)
}

fn first_money(line: &str) -> Option<i64> {
    line.split_whitespace().find_map(money)
}

/// "HOWARD Q CROW" -> "Howard Q Crow"; keeps "McDonald"-style names as typed when not all caps.
pub fn title_case(name: &str) -> String {
    name.split_whitespace()
        .map(|w| {
            if w.chars().any(|c| c.is_lowercase())
                || matches!(w, "II" | "III" | "IV" | "LLC" | "ETF" | "USA" | "US")
            {
                return w.to_string();
            }
            let lower = w.to_lowercase();
            let mut out = String::new();
            let mut up = true;
            for c in lower.chars() {
                if up && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    up = false;
                } else {
                    out.push(c);
                }
                if c == '-' || c == '\'' {
                    up = true;
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The account number a labelled line names ("Account # Z12-345678", "Account Number: 1234-5678",
/// "Account No. XXXX5678"), with its last four digits.
fn account_number(line: &str) -> Option<(String, String)> {
    let l = line.to_ascii_lowercase();
    let at = [
        "account #",
        "account number",
        "account no.",
        "account no ",
        "acct #",
    ]
    .iter()
    .filter_map(|k| l.find(k).map(|i| i + k.len()))
    .min()?;
    let rest = &line[at..];
    let tok = rest
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| matches!(c, ':' | '#' | ',' | ';' | '.')))
        .find(|t| t.chars().filter(|c| c.is_ascii_digit()).count() >= 4)?;
    let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
    if tok.len() > 20 {
        return None;
    }
    Some((tok.to_string(), digits[digits.len() - 4..].to_string()))
}

/// Registration words, longest first so "ROTH IRA" wins over "IRA".
const TYPES: &[(&str, AccountType)] = &[
    ("INHERITED IRA", AccountType::InheritedIra),
    ("BENEFICIARY IRA", AccountType::InheritedIra),
    ("ROLLOVER IRA", AccountType::RolloverIra),
    ("ROTH IRA", AccountType::RothIra),
    ("TRADITIONAL IRA", AccountType::TraditionalIra),
    ("SEP-IRA", AccountType::SepIra),
    ("SEP IRA", AccountType::SepIra),
    ("SIMPLE IRA", AccountType::SimpleIra),
    ("HEALTH SAVINGS", AccountType::Hsa),
    ("HSA", AccountType::Hsa),
    ("529", AccountType::College529),
    ("UNIQUE COLLEGE", AccountType::College529),
    ("UTMA", AccountType::Custodial),
    ("UGMA", AccountType::Custodial),
    ("JOINT WROS", AccountType::Joint),
    ("JOINT TENANTS", AccountType::Joint),
    ("JOINT", AccountType::Joint),
    ("COMMUNITY PROPERTY", AccountType::Joint),
    ("TRUST", AccountType::Trust),
    ("TTEE", AccountType::Trust),
    ("401(K)", AccountType::Workplace),
    ("401K", AccountType::Workplace),
    ("403(B)", AccountType::Workplace),
    ("BROKERAGELINK", AccountType::Workplace),
    ("IRA", AccountType::TraditionalIra),
    ("INDIVIDUAL", AccountType::Individual),
    ("CASH MANAGEMENT", AccountType::Individual),
    ("FIDELITY ACCOUNT", AccountType::Individual),
    ("BROKERAGE ACCOUNT", AccountType::Individual),
];

fn account_type(line: &str) -> Option<AccountType> {
    let u = line.to_ascii_uppercase();
    TYPES.iter().find_map(|(w, t)| {
        let hit = u.match_indices(w).any(|(i, _)| {
            let before = u[..i].chars().last();
            let after = u[i + w.len()..].chars().next();
            before.is_none_or(|c| !c.is_ascii_alphanumeric())
                && after.is_none_or(|c| !c.is_ascii_alphanumeric())
        });
        hit.then_some(*t)
    })
}

/// Words that are never part of a person's name on a registration line.
const NOT_NAMES: &[&str] = &[
    "FMTC",
    "CUSTODIAN",
    "CUST",
    "FOR",
    "TOD",
    "WROS",
    "TTEE",
    "TRUSTEE",
    "ACCOUNT",
    "INVESTMENT",
    "REPORT",
    "FIDELITY",
    "STATEMENT",
    "PAGE",
    "OF",
    "THE",
    "LLC",
    "INC",
];

/// A person's name: two to four words of letters (an initial is fine), none of them account
/// words.
fn person_name(s: &str) -> Option<String> {
    let words: Vec<&str> = s
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, ',' | '.' | ':' | ';')))
        .filter(|w| !w.is_empty())
        .collect();
    if !(2..=4).contains(&words.len()) {
        return None;
    }
    let ok = words.iter().all(|w| {
        w.chars()
            .all(|c| c.is_alphabetic() || c == '-' || c == '\'')
            && !NOT_NAMES.contains(&w.to_ascii_uppercase().as_str())
            && account_type(w).is_none()
    });
    ok.then(|| title_case(&words.join(" ")))
}

/// Owners (and a custodial account's child) from a registration line:
/// "JANE DOE AND JOHN DOE - JOINT WROS", "JANE DOE CUST FOR SAM DOE UTMA WA".
fn registration_people(line: &str) -> (Vec<String>, Option<String>) {
    let u = line.to_ascii_uppercase();
    if let Some(i) = u.find(" CUST FOR ").or_else(|| u.find(" CUSTODIAN FOR ")) {
        let owner = person_name(&line[..i]);
        let after = &line[i..];
        let after = after
            .split_once(" FOR ")
            .or_else(|| after.split_once(" for "))
            .map_or("", |(_, r)| r);
        let child_words: Vec<&str> = after
            .split_whitespace()
            .take_while(|w| account_type(w).is_none() && w.len() > 1 || w.len() == 1)
            .collect();
        let child = person_name(&child_words.join(" "));
        return (owner.into_iter().collect(), child);
    }
    let names_part = line.split(" - ").next().unwrap_or(line);
    // Cut the account words off the end ("JANE DOE ROTH IRA").
    let mut words: Vec<&str> = names_part.split_whitespace().collect();
    while words.last().is_some_and(|w| {
        account_type(w).is_some() || NOT_NAMES.contains(&w.to_ascii_uppercase().as_str())
    }) {
        words.pop();
    }
    let joined = words.join(" ");
    let owners = joined
        .split(" AND ")
        .flat_map(|p| p.split(" and "))
        .flat_map(|p| p.split(" & "))
        .filter_map(person_name)
        .collect();
    (owners, None)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    None,
    Holdings,
    Activity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Unknown,
    Trades,
    Income,
    Deposits,
    Withdrawals,
    Fees,
    In,
    Out,
    /// Money-market sweeps and pending trades repeat other lines; never imported.
    Skip,
}

fn section_of(l: &str) -> Option<Section> {
    let l = l.trim().to_ascii_lowercase();
    let starts = |p: &str| l.starts_with(p);
    Some(
        if starts("core fund activity")
            || starts("core account activity")
            || starts("trades pending")
            || starts("daily additions")
            || starts("estimated cash flow")
        {
            Section::Skip
        } else if starts("securities bought")
            || starts("securities transferred")
            || starts("trades")
        {
            Section::Trades
        } else if starts("dividends") || starts("income") || starts("interest") {
            Section::Income
        } else if starts("deposits") || starts("contributions") || starts("additions") {
            Section::Deposits
        } else if starts("withdrawals")
            || starts("distributions")
            || starts("subtractions")
            || starts("bill payments")
            || starts("checks written")
            || starts("debit card")
        {
            Section::Withdrawals
        } else if starts("fees") {
            Section::Fees
        } else if starts("exchanges in") || starts("other activity in") || starts("transfers in") {
            Section::In
        } else if starts("exchanges out") || starts("other activity out") || starts("transfers out")
        {
            Section::Out
        } else {
            return None;
        },
    )
}

fn holding_class(l: &str) -> Option<(AssetKind, bool)> {
    let l = l.trim().to_ascii_lowercase();
    let starts = |p: &str| l.starts_with(p);
    Some(
        if starts("core account") || starts("money market") || starts("cash") || starts("sweep") {
            (AssetKind::Cash, false)
        } else if starts("stocks")
            || starts("common stock")
            || starts("equities")
            || starts("preferred stock")
        {
            (AssetKind::Stock, true)
        } else if starts("mutual funds")
            || starts("exchange traded")
            || starts("etps")
            || starts("etfs")
            || starts("stock funds")
        {
            (AssetKind::Stock, false)
        } else if starts("bond funds")
            || starts("bonds")
            || starts("fixed income")
            || starts("certificates of deposit")
            || starts("treasur")
            || starts("municipal")
            || starts("corporate bonds")
        {
            (AssetKind::Bond, false)
        } else if starts("options") || starts("other") {
            (AssetKind::Other, false)
        } else {
            return None;
        },
    )
}

/// "01/15" or "01/15/2026" at the start of a line, with the rest of the line.
fn leading_day(line: &str, end: Option<NaiveDate>) -> Option<(NaiveDate, &str)> {
    let t = line.trim_start();
    let tok = t.split_whitespace().next()?;
    let rest = t[tok.len()..].trim_start();
    let parts: Vec<&str> = tok.split('/').collect();
    let (m, d, y) = match parts.as_slice() {
        [m, d] => (m.parse::<u32>().ok()?, d.parse::<u32>().ok()?, None),
        [m, d, y] => {
            let y: i32 = y.parse().ok()?;
            (
                m.parse().ok()?,
                d.parse().ok()?,
                Some(if y < 100 { 2000 + y } else { y }),
            )
        }
        _ => return None,
    };
    let year = match (y, end) {
        (Some(y), _) => y,
        // A December line on a January statement belongs to the year before.
        (None, Some(e)) if m > e.month() => e.year() - 1,
        (None, Some(e)) => e.year(),
        (None, None) => return None,
    };
    Some((NaiveDate::from_ymd_opt(year, m, d)?, rest))
}

fn is_total(l: &str) -> bool {
    let l = l.trim_start().to_ascii_lowercase();
    l.starts_with("total") || l.starts_with("subtotal") || l.starts_with("net ")
}

/// A line that is only a security's name: capital letters and no figures ("M CAL MAINE FOODS
/// INC COM NEW", "FIDELITY MONEY MARKET (SPRXX)").
fn looks_like_name(l: &str) -> bool {
    let letters = l.chars().filter(|c| c.is_alphabetic()).count();
    letters >= 4
        && l.chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase())
        && !l
            .split_whitespace()
            .any(|t| number(t).is_some_and(|(_, d, n)| d || n > 0))
        && !is_total(l)
}

/// A holdings line: a name, then figures where one value is about quantity times price.
fn holding_line(line: &str, kind: AssetKind, single: bool) -> Option<StatementHolding> {
    if is_total(line) {
        return None;
    }
    let toks: Vec<&str> = line.split_whitespace().collect();
    // "FIDELITY 500 INDEX FUND": a whole number inside a name is part of the name.
    let figure = |t: &&str| number(t).is_some_and(|(_, dollar, d)| dollar || d > 0);
    let first_num = toks
        .iter()
        .position(|t| figure(t) || *t == "-" || *t == "--")?;
    // Markers that aren't part of the name: "M" (held on margin) before it, "TF" (in
    // transfer) and "unavailable" (no starting value) after it.
    let mut words: Vec<&str> = toks[..first_num]
        .iter()
        .copied()
        .filter(|w| {
            !matches!(
                w.to_ascii_lowercase().as_str(),
                "unavailable" | "tf" | "n/a"
            )
        })
        .collect();
    if words.len() > 2 && words[0] == "M" {
        words.remove(0);
    }
    let name_raw = words.join(" ");
    if name_raw.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        return None;
    }
    let nums: Vec<(f64, bool, usize)> =
        toks[first_num..].iter().filter_map(|t| number(t)).collect();
    let mut symbol = None;
    let mut name = name_raw.clone();
    if let (Some(o), Some(c)) = (name_raw.rfind('('), name_raw.rfind(')')) {
        if o < c {
            let s = name_raw[o + 1..c].trim();
            if !s.is_empty()
                && s.len() <= 6
                && s.chars().all(|ch| ch.is_ascii_alphanumeric())
                && s.chars().any(|ch| ch.is_ascii_uppercase())
            {
                symbol = Some(s.to_string());
                name = format!("{}{}", &name_raw[..o], &name_raw[c + 1..])
                    .trim()
                    .to_string();
            }
        }
    }
    // Quantity: a plain number (no $) with 3 or more decimals, or any plain number before a price.
    let qty_i = nums.iter().position(|(_, dollar, d)| !dollar && *d >= 3);
    // The price follows the quantity; some lines print it without a dollar sign.
    let price_i = qty_i.and_then(|q| {
        nums.iter()
            .enumerate()
            .skip(q + 1)
            .find(|(_, (_, _, d))| *d >= 3)
            .map(|(i, _)| i)
    });
    let value = match (qty_i, price_i) {
        (Some(q), Some(p)) => {
            let want = nums[q].0 * nums[p].0;
            nums.iter()
                .filter(|(_, _, d)| *d == 2)
                .map(|(v, _, _)| *v)
                .min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs()))
                .filter(|v| want > 0.0 && (v - want).abs() <= want * 0.02 + 1.0)
        }
        _ => None,
    };
    let (value, quantity, price) = match value {
        Some(v) => (
            v,
            qty_i.map(|q| nums[q].0),
            price_i.map(|p| (nums[p].0 * 100.0).round() as i64),
        ),
        // No quantity and price (cash, a CD): the only money amount, or the last one when the
        // line also shows the starting value.
        None if qty_i.is_none() && price_i.is_none() && symbol.is_some() => {
            let m: Vec<f64> = nums
                .iter()
                .filter(|(_, _, d)| *d == 2)
                .map(|(v, _, _)| *v)
                .collect();
            (*m.first()?, None, None)
        }
        None => return None,
    };
    if value <= 0.0 {
        return None;
    }
    let upper = name.to_ascii_uppercase();
    let kind = if upper.contains("MONEY MARKET")
        || upper.contains("CASH RESERVES")
        || upper.contains("GOVT MM")
        || upper.contains("GOVERNMENT MONEY")
    {
        AssetKind::Cash
    } else if upper.contains("BOND")
        || upper.contains("TREASURY")
        || upper.contains("INCOME FUND")
        || upper.contains("TIPS")
    {
        AssetKind::Bond
    } else {
        kind
    };
    let single = single
        && !upper.contains("FUND")
        && !upper.contains("ETF")
        && !upper.contains("INDEX")
        && !upper.contains("TRUST");
    Some(StatementHolding {
        name: title_case(&name),
        symbol,
        quantity,
        price_cents: price,
        value: Money::from_cents((value * 100.0).round() as i64),
        kind,
        single_stock: single && kind == AssetKind::Stock,
    })
}

/// Words in an activity line's description that only repeat the table's columns.
fn tidy_payee(rest: &str) -> String {
    let toks: Vec<&str> = rest.split_whitespace().collect();
    let cut = toks
        .iter()
        .position(|t| {
            number(t).is_some_and(|(_, dollar, d)| dollar || d > 0) || *t == "-" || *t == "--"
        })
        .unwrap_or(toks.len());
    toks[..cut]
        .iter()
        // CUSIPs (9 characters, mostly digits) say nothing to a person.
        .filter(|t| !(t.len() == 9 && t.chars().filter(|c| c.is_ascii_digit()).count() >= 5))
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

fn activity_line(line: &str, section: Section, end: Option<NaiveDate>) -> Option<ParsedTxn> {
    if section == Section::Skip || is_total(line) {
        return None;
    }
    let (day, rest) = leading_day(line, end)?;
    let last = rest.split_whitespace().last()?;
    let cents = money(last)?;
    let payee = tidy_payee(rest);
    if payee.is_empty() || cents == 0 {
        return None;
    }
    let explicit = last.starts_with('-')
        || last.starts_with('(')
        || last.starts_with("$-")
        || last.starts_with('+');
    let upper = payee.to_ascii_uppercase();
    let signed = if explicit {
        cents
    } else {
        let out = match section {
            Section::Withdrawals | Section::Fees | Section::Out => true,
            Section::Trades => upper.contains("BOUGHT") || upper.contains("BUY"),
            _ => upper.contains("REINVEST") || upper.contains("FEE") || upper.contains("WITHDRAW"),
        };
        if out {
            -cents.abs()
        } else {
            cents.abs()
        }
    };
    Some(ParsedTxn {
        day,
        amount: Money::from_cents(signed),
        payee: plain_payee(&title_case(&payee)),
        memo: String::new(),
    })
}

/// Broker shorthand a person wouldn't recognise, in plain words ("Participant Cur Yr" is an HSA
/// or IRA contribution for this year).
fn plain_payee(payee: &str) -> String {
    let low = payee.to_ascii_lowercase();
    let year =
        if low.contains("cur yr") || low.contains("current yr") || low.contains("current year") {
            Some("this year")
        } else if low.contains("prior yr") || low.contains("prior year") || low.contains("prev yr")
        {
            Some("last year")
        } else {
            None
        };
    match year {
        Some(y) if low.starts_with("participant") => format!("Your contribution for {y}"),
        Some(y) if low.starts_with("employer") => format!("Employer contribution for {y}"),
        _ => payee.to_string(),
    }
}

/// The statement period: the first line that holds two dates ("January 1, 2026 - January 31,
/// 2026", "Statement Period: 01/01/2026 to 01/31/2026").
fn period(text: &str) -> (Option<NaiveDate>, Option<NaiveDate>) {
    for line in text.lines().take(400) {
        let d = dates_in(line);
        if d.len() >= 2 && d[0] < d[1] && (d[1] - d[0]).num_days() <= 400 {
            return (Some(d[0]), Some(d[1]));
        }
    }
    (None, None)
}

/// Whether the text reads like an investment statement at all.
pub fn looks_like(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    let summary = t.contains("ending account value")
        || t.contains("ending market value")
        || t.contains("ending value")
        || t.contains("total account value")
        || t.contains("ending balance");
    let invest = t.contains("investment report")
        || t.contains("holdings")
        || t.contains("positions")
        || t.contains("portfolio")
        || t.contains("securities");
    summary && invest
}

fn institution(text: &str) -> String {
    if let Some(b) = crate::billers::find(text) {
        if b.sector == crate::billers::Sector::Brokerage {
            return b.name.to_string();
        }
    }
    let l = text.to_ascii_lowercase();
    if l.contains("fidelity") {
        return "Fidelity".into();
    }
    String::new()
}

/// Headings a PDF's text often runs straight onto the line before ("... - JOINT WROSHoldings").
const GLUED: &[&str] = &[
    "Account Summary",
    "Holdings",
    "Activity",
    "Estimated Cash Flow",
    "Income Summary",
];

/// Cut a heading run onto the end of a capitalised line back onto its own line.
fn unglue(line: &str) -> Vec<String> {
    for g in GLUED {
        if let Some(head) = line.trim_end().strip_suffix(g).or_else(|| {
            line.find(g)
                .filter(|i| *i > 0)
                .map(|i| &line[..i])
                .filter(|h| line[h.len()..].trim_start().len() <= g.len() + 2)
        }) {
            if head.chars().last().is_some_and(|c| c.is_ascii_uppercase())
                && head
                    .chars()
                    .filter(|c| c.is_alphabetic())
                    .all(|c| c.is_uppercase())
            {
                return vec![head.to_string(), line[head.len()..].trim().to_string()];
            }
        }
    }
    vec![line.to_string()]
}

/// A line that ends in a money amount.
fn ends_in_money(l: &str) -> bool {
    l.split_whitespace().last().and_then(money).is_some()
}

/// The statement's lines, tidied: headings cut off the line they ran onto, and an activity
/// entry printed over several lines ("01/12 FIDELITY MONEY MARKET" / "REDEEMED TO COVER..." /
/// "31617H201 You Sold -10,062.290 - - $10,062.29") put back on one.
fn tidy_lines(text: &str) -> Vec<String> {
    let raw: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .flat_map(unglue)
        .collect();
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let l = &raw[i];
        let dated = leading_day(l, NaiveDate::from_ymd_opt(2000, 12, 31)).is_some();
        if dated && !ends_in_money(l) {
            let mut joined = l.clone();
            let mut j = i + 1;
            while j < raw.len() && j <= i + 4 {
                let n = &raw[j];
                // A new entry starts with a day like the first ("01/27"); a full date
                // ("01/28/26 PAYABLE DTE") inside the description carries it on.
                let new_entry = leading_day(n, NaiveDate::from_ymd_opt(2000, 12, 31)).is_some()
                    && n.split_whitespace().next().map(|t| t.matches('/').count())
                        == l.split_whitespace().next().map(|t| t.matches('/').count());
                if new_entry || is_total(n) || section_of(n).is_some() {
                    break;
                }
                joined.push(' ');
                joined.push_str(n);
                j += 1;
                if ends_in_money(n) {
                    break;
                }
            }
            if ends_in_money(&joined) {
                out.push(joined);
                i = j;
                continue;
            }
        }
        out.push(l.clone());
        i += 1;
    }
    out
}

/// Read an investment statement. `None` when the text isn't one or names no account.
pub fn parse(text: &str) -> Option<InvestmentStatement> {
    if !looks_like(text) {
        return None;
    }
    let (period_start, period_end) = period(text);
    let mut accounts: Vec<InvestmentAccount> = vec![];
    let mut cur: Option<usize> = None;
    let mut region = Region::None;
    let mut section = Section::Unknown;
    let mut class = (AssetKind::Other, false);
    let mut pending_beneficiary = false;
    // A holding's name printed on a line of its own, its figures on the next.
    let mut pending_name: Option<String> = None;
    for line in tidy_lines(text) {
        let l = line.as_str();
        let low = l.to_ascii_lowercase();
        if let Some((number, last4)) = account_number(l) {
            let i = match accounts
                .iter()
                .position(|a| a.last4 == last4 && a.number == number)
            {
                Some(i) => i,
                None => {
                    accounts.push(InvestmentAccount {
                        number,
                        last4,
                        registration: String::new(),
                        kind: AccountType::Other,
                        owners: vec![],
                        minor: None,
                        beneficiaries: vec![],
                        beginning: None,
                        ending: None,
                        holdings: vec![],
                        activity: vec![],
                    });
                    accounts.len() - 1
                }
            };
            if cur != Some(i) {
                cur = Some(i);
                region = Region::None;
                section = Section::Unknown;
            }
            // The registration often shares the line ("Account # Z12-345678 JANE DOE - ROTH IRA").
            let a = &mut accounts[i];
            if a.registration.is_empty() {
                if let Some(t) = account_type(l) {
                    let after = l
                        .split_whitespace()
                        .skip_while(|w| !w.chars().any(|c| c.is_ascii_digit()))
                        .skip(1)
                        .collect::<Vec<_>>()
                        .join(" ");
                    if !after.is_empty() && account_type(&after).is_some() {
                        a.registration = after.clone();
                        a.kind = t;
                        let (owners, minor) = registration_people(&after);
                        a.owners = owners;
                        a.minor = minor;
                    }
                }
            }
            continue;
        }
        let Some(i) = cur else { continue };
        let a = &mut accounts[i];
        // Registration on its own line, near the account number.
        if a.registration.is_empty() && region == Region::None && !low.contains('$') {
            if let Some(t) = account_type(l) {
                let (owners, minor) = registration_people(l);
                if !owners.is_empty() || l.contains(" - ") {
                    a.registration = l.to_string();
                    a.kind = t;
                    a.owners = owners;
                    a.minor = minor;
                    continue;
                }
            }
        }
        if low.contains("beneficiar") {
            let after = l.split_once(':').map(|(_, r)| r).unwrap_or("");
            let names: Vec<String> = after
                .split([',', ';'])
                .flat_map(|p| p.split(" and "))
                .filter_map(|p| person_name(p.split('(').next().unwrap_or(p)))
                .collect();
            pending_beneficiary = names.is_empty();
            for n in names {
                if !a.beneficiaries.contains(&n) {
                    a.beneficiaries.push(n);
                }
            }
            continue;
        }
        if pending_beneficiary {
            pending_beneficiary = false;
            if let Some(n) = person_name(l.split('(').next().unwrap_or(l)) {
                if !a.beneficiaries.contains(&n) {
                    a.beneficiaries.push(n);
                }
                continue;
            }
        }
        if a.beginning.is_none()
            && (low.starts_with("beginning account value")
                || low.starts_with("beginning market value")
                || low.starts_with("beginning value")
                || low.starts_with("beginning balance"))
        {
            a.beginning = first_money(l).map(Money::from_cents);
            continue;
        }
        if a.ending.is_none()
            && (low.starts_with("ending account value")
                || low.starts_with("ending market value")
                || low.starts_with("ending value")
                || low.starts_with("ending balance")
                || low.starts_with("total account value"))
        {
            a.ending = first_money(l).map(Money::from_cents);
            continue;
        }
        if low.starts_with("holdings")
            || low.starts_with("positions")
            || low.starts_with("portfolio holdings")
        {
            region = Region::Holdings;
            class = (AssetKind::Other, false);
            continue;
        }
        if low.starts_with("activity")
            || low.starts_with("transaction details")
            || low.starts_with("account activity")
        {
            region = Region::Activity;
            section = Section::Unknown;
            continue;
        }
        match region {
            Region::Holdings => {
                if let Some(c) = holding_class(l) {
                    // A heading has no figures ("Core Account"); "CASH TF $44,937.71 ..." is a
                    // holding.
                    if !l
                        .split_whitespace()
                        .any(|t| number(t).is_some_and(|(_, d, n)| d || n > 0))
                    {
                        class = c;
                        continue;
                    }
                }
                // The figures of a name printed on the line before start with its symbol or
                // a dash ("(CALM) unavailable 100.000 ...", "-- 7-day yield: ...").
                let carries_on = l.starts_with('(') || l.starts_with("--");
                let joined = pending_name
                    .take()
                    .filter(|_| carries_on)
                    .map(|n| format!("{n} {l}"));
                if let Some(h) = joined
                    .as_deref()
                    .and_then(|j| holding_line(j, class.0, class.1))
                    .or_else(|| holding_line(l, class.0, class.1))
                {
                    a.holdings.push(h);
                } else if looks_like_name(l) && account_type(l).is_none() {
                    pending_name = Some(l.to_string());
                }
            }
            Region::Activity => {
                if let Some(s) = section_of(l) {
                    if leading_day(l, period_end).is_none() {
                        section = s;
                        continue;
                    }
                }
                if let Some(t) = activity_line(l, section, period_end) {
                    a.activity.push(t);
                }
            }
            Region::None => {}
        }
    }
    accounts.retain(|a| a.ending.is_some() || !a.holdings.is_empty() || !a.activity.is_empty());
    if accounts.is_empty() {
        return None;
    }
    Some(InvestmentStatement {
        institution: institution(text),
        period_start,
        period_end,
        accounts,
    })
}

#[cfg(test)]
mod tests;
