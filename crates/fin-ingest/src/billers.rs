//! A directory of common US banks, card issuers, brokerages, utilities, phone and internet
//! companies and insurers, so a bill or statement can be named with the company's full name
//! ("Puget Sound Energy", not "PSE" or "pse.com"). Matching is on words in the document's text;
//! nothing is looked up online.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sector {
    Bank,
    Card,
    Brokerage,
    Utility,
    Phone,
    Internet,
    Insurance,
    Loan,
}

impl Sector {
    /// What a document from this kind of company usually is, for its file name.
    pub fn document(self) -> &'static str {
        match self {
            Sector::Bank => "statement",
            Sector::Card => "statement",
            Sector::Brokerage => "statement",
            Sector::Loan => "statement",
            Sector::Utility | Sector::Phone | Sector::Internet | Sector::Insurance => "bill",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Biller {
    /// Full name, as it goes in file and folder names.
    pub name: &'static str,
    pub sector: Sector,
    /// Lower-case phrases or web addresses that identify it. Short abbreviations only match as
    /// whole words.
    pub aliases: &'static [&'static str],
}

use Sector::*;

macro_rules! b {
    ($name:expr, $sector:expr, [$($a:expr),* $(,)?]) => {
        Biller { name: $name, sector: $sector, aliases: &[$($a),*] }
    };
}

pub const BILLERS: &[Biller] = &[
    // Banks and card issuers
    b!("Chase", Bank, ["jpmorgan chase", "chase.com", "chase bank"]),
    b!(
        "Bank of America",
        Bank,
        ["bank of america", "bankofamerica.com"]
    ),
    b!("Wells Fargo", Bank, ["wells fargo", "wellsfargo.com"]),
    b!("Citibank", Bank, ["citibank", "citi.com", "citicards"]),
    b!("Capital One", Card, ["capital one", "capitalone.com"]),
    b!(
        "American Express",
        Card,
        ["american express", "americanexpress.com"]
    ),
    b!(
        "Discover",
        Card,
        [
            "discover.com",
            "discover bank",
            "discover card",
            "discover it"
        ]
    ),
    b!("U.S. Bank", Bank, ["u.s. bank", "us bank", "usbank.com"]),
    b!("PNC Bank", Bank, ["pnc bank", "pnc.com"]),
    b!("Truist", Bank, ["truist"]),
    b!("TD Bank", Bank, ["td bank", "tdbank.com"]),
    b!("Ally Bank", Bank, ["ally bank", "ally.com"]),
    b!(
        "Marcus by Goldman Sachs",
        Bank,
        ["marcus by goldman", "marcus.com"]
    ),
    b!("Synchrony Bank", Card, ["synchrony"]),
    b!("Barclays", Card, ["barclays"]),
    b!("Citizens Bank", Bank, ["citizens bank", "citizensbank.com"]),
    b!("Fifth Third Bank", Bank, ["fifth third", "53.com"]),
    b!("KeyBank", Bank, ["keybank", "key.com"]),
    b!("Regions Bank", Bank, ["regions bank", "regions.com"]),
    b!(
        "Huntington Bank",
        Bank,
        ["huntington national", "huntington.com"]
    ),
    b!("M&T Bank", Bank, ["m&t bank", "mtb.com"]),
    b!("BMO", Bank, ["bmo harris", "bmo.com"]),
    b!(
        "Navy Federal Credit Union",
        Bank,
        ["navy federal", "navyfederal.org"]
    ),
    b!("USAA", Bank, ["usaa"]),
    b!("BECU", Bank, ["becu", "boeing employees credit union"]),
    b!(
        "First Tech Federal Credit Union",
        Bank,
        [
            "first tech federal credit union",
            "first tech federal",
            "first tech fcu",
            "firsttechfed.com"
        ]
    ),
    b!("SoFi", Bank, ["sofi.com", "sofi bank"]),
    b!("Chime", Bank, ["chime.com"]),
    b!("Apple Card", Card, ["apple card", "goldman sachs bank usa"]),
    b!("Bilt", Card, ["bilt"]),
    // Brokerages and retirement
    b!(
        "Fidelity",
        Brokerage,
        [
            "fidelity investments",
            "fidelity.com",
            "fidelity brokerage",
            "fidelity"
        ]
    ),
    b!(
        "Charles Schwab",
        Brokerage,
        ["charles schwab", "schwab.com"]
    ),
    b!("Vanguard", Brokerage, ["vanguard"]),
    b!("E*TRADE", Brokerage, ["e*trade", "etrade"]),
    b!("Merrill", Brokerage, ["merrill lynch", "merrill edge"]),
    b!("Morgan Stanley", Brokerage, ["morgan stanley"]),
    b!("Robinhood", Brokerage, ["robinhood"]),
    b!("Interactive Brokers", Brokerage, ["interactive brokers"]),
    b!("TIAA", Brokerage, ["tiaa"]),
    b!("Empower", Brokerage, ["empower retirement", "empower.com"]),
    b!(
        "T. Rowe Price",
        Brokerage,
        ["t. rowe price", "troweprice.com"]
    ),
    b!("Edward Jones", Brokerage, ["edward jones"]),
    b!("Betterment", Brokerage, ["betterment"]),
    b!("Wealthfront", Brokerage, ["wealthfront"]),
    // Loans
    b!("Rocket Mortgage", Loan, ["rocket mortgage"]),
    b!("Mr. Cooper", Loan, ["mr. cooper", "mrcooper.com"]),
    b!(
        "Carrington Mortgage",
        Loan,
        [
            "carrington mortgage",
            "carrington ms",
            "carringtonms.com",
            "carrington"
        ]
    ),
    b!("PennyMac", Loan, ["pennymac"]),
    b!("Shellpoint Mortgage", Loan, ["shellpoint"]),
    b!("Freedom Mortgage", Loan, ["freedom mortgage"]),
    b!("Newrez", Loan, ["newrez"]),
    b!("Navient", Loan, ["navient"]),
    b!("Nelnet", Loan, ["nelnet"]),
    b!("MOHELA", Loan, ["mohela"]),
    // Utilities
    b!(
        "Puget Sound Energy",
        Utility,
        ["puget sound energy", "pse.com"]
    ),
    b!("Seattle City Light", Utility, ["seattle city light"]),
    b!(
        "Seattle Public Utilities",
        Utility,
        ["seattle public utilities"]
    ),
    b!(
        "Pacific Gas and Electric",
        Utility,
        ["pacific gas and electric", "pg&e", "pge.com"]
    ),
    b!(
        "Southern California Edison",
        Utility,
        ["southern california edison", "sce.com"]
    ),
    b!(
        "San Diego Gas & Electric",
        Utility,
        ["san diego gas", "sdge.com"]
    ),
    b!("SoCalGas", Utility, ["southern california gas", "socalgas"]),
    b!(
        "Con Edison",
        Utility,
        ["con edison", "consolidated edison", "coned.com"]
    ),
    b!("Duke Energy", Utility, ["duke energy"]),
    b!("Dominion Energy", Utility, ["dominion energy"]),
    b!(
        "Florida Power & Light",
        Utility,
        [
            "florida power & light",
            "florida power and light",
            "fpl.com"
        ]
    ),
    b!("Georgia Power", Utility, ["georgia power"]),
    b!("Xcel Energy", Utility, ["xcel energy"]),
    b!("ComEd", Utility, ["commonwealth edison", "comed.com"]),
    b!("PECO", Utility, ["peco energy", "peco.com"]),
    b!("National Grid", Utility, ["national grid"]),
    b!("Eversource", Utility, ["eversource"]),
    b!(
        "Portland General Electric",
        Utility,
        ["portland general electric"]
    ),
    b!(
        "Pacific Power",
        Utility,
        ["pacific power", "pacificpower.net"]
    ),
    b!("Avista", Utility, ["avista"]),
    b!(
        "Arizona Public Service",
        Utility,
        ["arizona public service", "aps.com"]
    ),
    b!("DTE Energy", Utility, ["dte energy"]),
    b!("Consumers Energy", Utility, ["consumers energy"]),
    b!("Ameren", Utility, ["ameren"]),
    b!("Entergy", Utility, ["entergy"]),
    b!("CenterPoint Energy", Utility, ["centerpoint energy"]),
    b!("American Water", Utility, ["american water", "amwater.com"]),
    b!("Waste Management", Utility, ["waste management", "wm.com"]),
    b!("Republic Services", Utility, ["republic services"]),
    // Phone and internet
    b!("Verizon", Phone, ["verizon"]),
    b!("AT&T", Phone, ["at&t", "att.com"]),
    b!("T-Mobile", Phone, ["t-mobile", "t-mobile.com"]),
    b!("Xfinity", Internet, ["xfinity", "comcast"]),
    b!(
        "Spectrum",
        Internet,
        [
            "spectrum.net",
            "charter communications",
            "spectrum internet"
        ]
    ),
    b!(
        "Cox Communications",
        Internet,
        ["cox communications", "cox.com"]
    ),
    b!("Optimum", Internet, ["optimum", "altice"]),
    b!(
        "CenturyLink",
        Internet,
        ["centurylink", "lumen technologies"]
    ),
    b!(
        "Frontier Communications",
        Internet,
        ["frontier communications", "frontier.com"]
    ),
    b!("Ziply Fiber", Internet, ["ziply"]),
    b!("Google Fiber", Internet, ["google fiber"]),
    b!("Mint Mobile", Phone, ["mint mobile"]),
    b!("Visible", Phone, ["visible.com"]),
    b!("DIRECTV", Internet, ["directv"]),
    b!("DISH Network", Internet, ["dish network"]),
    // Insurance
    b!("State Farm", Insurance, ["state farm"]),
    b!("GEICO", Insurance, ["geico"]),
    b!(
        "Progressive",
        Insurance,
        [
            "progressive casualty",
            "progressive insurance",
            "progressive.com"
        ]
    ),
    b!("Allstate", Insurance, ["allstate"]),
    b!("Liberty Mutual", Insurance, ["liberty mutual"]),
    b!("Farmers Insurance", Insurance, ["farmers insurance"]),
    b!(
        "Nationwide",
        Insurance,
        ["nationwide mutual", "nationwide.com"]
    ),
    b!(
        "Travelers",
        Insurance,
        ["travelers insurance", "travelers.com"]
    ),
    b!(
        "American Family Insurance",
        Insurance,
        ["american family insurance", "amfam"]
    ),
    b!("PEMCO", Insurance, ["pemco"]),
    b!("Kaiser Permanente", Insurance, ["kaiser permanente"]),
    b!(
        "UnitedHealthcare",
        Insurance,
        ["unitedhealthcare", "united healthcare"]
    ),
    b!("Blue Cross Blue Shield", Insurance, ["blue cross", "bcbs"]),
    b!("Premera Blue Cross", Insurance, ["premera"]),
    b!("Regence", Insurance, ["regence"]),
    b!("Aetna", Insurance, ["aetna"]),
    b!("Cigna", Insurance, ["cigna"]),
    b!("Humana", Insurance, ["humana"]),
    b!("Medicare", Insurance, ["medicare premium bill", "cms.gov"]),
];

/// True when `needle` occurs in `hay` on word boundaries ("usaa" in "usaa.com" yes, "bcbs" in
/// "abcbs" no).
fn whole_word(hay: &str, needle: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(p) = hay[from..].find(needle) {
        let at = from + p;
        let before = hay[..at].chars().next_back();
        let after = hay[at + needle.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            return Some(at);
        }
        from = at + needle.len().max(1);
        if from >= hay.len() {
            break;
        }
    }
    None
}

/// Words that mark a line as money going to or coming from somewhere else ("Wire Tfr To Bank",
/// "ACH deposit from", "Payment to"), so a company named there is the other side, not the issuer.
const MOVEMENT: &[&str] = &[
    "wire",
    "tfr",
    "transfer",
    "transferred",
    "ach",
    "zelle",
    "payee",
    "paid to",
    "payment to",
    "payment from",
    "deposit from",
    "to bank",
    "from bank",
    "check #",
    "bill pay",
    "xfer",
    "eft",
    "ach deposit",
    "ach credit",
    "ach debit",
    "direct debit",
    "epay",
    "autopay",
    "online pmt",
];

/// Short names banks go by inside transaction lines, which aren't safe for telling who sent a
/// whole statement ("VGI" for Vanguard, "BofA", a bare "Chase"): used only for the other side
/// of a line.
const LINE_ALIASES: &[(&str, &[&str])] = &[
    ("Vanguard", &["vgi", "vanguard group", "vanguard 529"]),
    ("Chase", &["chase", "jpmorgan", "jpm chase"]),
    (
        "Bank of America",
        &["bofa", "bk of amer", "bank of amer", "boa"],
    ),
    (
        "Wells Fargo",
        &["wells fargo bank", "wf bank", "wellsfargo"],
    ),
    ("KeyBank", &["key bank", "keybank na"]),
    ("Charles Schwab", &["schwab"]),
    ("Fidelity", &["fid bkg svc", "fidelity"]),
    ("Citibank", &["citi"]),
    ("U.S. Bank", &["usbank"]),
    ("American Express", &["amex", "american exp"]),
    ("Discover", &["discover"]),
    ("Capital One", &["cap one", "capital one"]),
];

/// A masked account number ("******2103", "xxxx1234", "...5678"): always someone's account
/// being paid or paid from, written inside a transaction.
fn has_masked_number(l: &str) -> bool {
    let b = l.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if matches!(b[i], b'*' | b'x' | b'X' | b'.') {
            let start = i;
            while i < b.len() && b[i] == b[start] {
                i += 1;
            }
            let run = i - start;
            let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            let word_start = start == 0 || !b[start - 1].is_ascii_alphanumeric();
            if run >= 3 && digits >= 3 && word_start {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

/// Which lines of `text` describe a transfer or payment to or from another company: a line with
/// a movement word or a masked account number, and the lines that carry its description on
/// (up to three, until a blank line, a new dated line or a total).
fn counterparty_lines(text: &str) -> Vec<bool> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![false; lines.len()];
    let starts_dated = |l: &str| {
        let t = l.trim_start();
        t.len() >= 5
            && t.as_bytes()[..2].iter().all(|c| c.is_ascii_digit())
            && t.as_bytes()[2] == b'/'
    };
    let mut carry = 0;
    for (i, l) in lines.iter().enumerate() {
        let low = l.to_lowercase();
        let blank = l.trim().is_empty();
        if blank || starts_dated(l) || low.trim_start().starts_with("total") {
            carry = 0;
        }
        let moving = MOVEMENT.iter().any(|m| whole_word(&low, m).is_some()) || has_masked_number(l);
        if moving {
            out[i] = true;
            carry = 3;
            // A masked number can end a description that began on a dated line a line or two
            // above.
            if has_masked_number(l) {
                let from = i.saturating_sub(2);
                let blank_between = (from..i).any(|j| lines[j].trim().is_empty());
                if let Some(d) = (from..i).rev().find(|j| starts_dated(lines[*j])) {
                    if !blank_between {
                        out[d..i].iter_mut().for_each(|x| *x = true);
                    }
                }
            }
        } else if carry > 0 && !blank {
            out[i] = true;
            carry -= 1;
        }
    }
    out
}

/// The company a document is from, when the directory knows it. The company named nearest the
/// top wins (a bill from Puget Sound Energy that mentions paying "with your Chase card" is
/// still Puget Sound Energy); on a tie the longer phrase wins. Companies named only as the
/// other side of a transfer or payment ("Wire Tfr To Bank ... WELLS FARGO BANK, NA ******2103"
/// on a Fidelity statement) never count: they are where money went, not who sent the document.
pub fn find(text: &str) -> Option<&'static Biller> {
    let skip = counterparty_lines(text);
    let kept: String = text
        .lines()
        .zip(skip.iter().chain(std::iter::repeat(&false)))
        .map(|(l, s)| if *s { "" } else { l })
        .collect::<Vec<_>>()
        .join("\n");
    let t = kept.to_lowercase();
    let mut best: Option<(usize, usize, &'static Biller)> = None;
    for b in BILLERS {
        for a in b.aliases {
            if let Some(at) = whole_word(&t, a) {
                let better = match best {
                    None => true,
                    Some((pos, len, _)) => at < pos || (at == pos && a.len() > len),
                };
                if better {
                    best = Some((at, a.len(), b));
                }
            }
        }
    }
    best.map(|(_, _, b)| b)
}

/// The other side of a transfer line on a statement: the bank or broker money went to or came
/// from ("Wire Tfr To Bank ... WELLS FARGO BANK, NA ******2103" -> Wells Fargo, "2103"), when
/// the line names one and reads as a transfer (a movement word or a masked account number).
pub fn counterparty(line: &str) -> Option<(&'static Biller, Option<String>)> {
    let low = line.to_lowercase();
    let moving = MOVEMENT.iter().any(|m| whole_word(&low, m).is_some()) || has_masked_number(line);
    if !moving {
        return None;
    }
    let mut best: Option<(usize, &'static Biller)> = None;
    for b in BILLERS
        .iter()
        .filter(|b| matches!(b.sector, Sector::Bank | Sector::Brokerage))
    {
        for a in b.aliases.iter().chain(line_aliases(b.name)) {
            if let Some(at) = whole_word(&low, a) {
                // The last bank named is the one the account number belongs to ("... BANC OF
                // CALIFORNIA WELLS FARGO BANK, NA ******9999": routed through one, held at the other).
                if best.is_none_or(|(p, _)| at > p) {
                    best = Some((at, b));
                }
            }
        }
    }
    let (_, bank) = best?;
    Some((bank, masked_last4(line)))
}

fn line_aliases(name: &str) -> impl Iterator<Item = &'static &'static str> + '_ {
    LINE_ALIASES
        .iter()
        .filter(move |(n, _)| *n == name)
        .flat_map(|(_, a)| a.iter())
}

/// What kind of account the other side of a line is, when the line says ("Vgi 529 Ach
/// Deposit" -> a 529 plan): Golden's kind for it and the words for its name.
pub fn account_kind_hint(line: &str) -> Option<(&'static str, &'static str)> {
    let low = line.to_lowercase();
    let has = |w: &str| whole_word(&low, w).is_some();
    if has("529") || has("college savings") || has("education savings") {
        Some(("investment", "529"))
    } else if has("roth") {
        Some(("retirement", "Roth IRA"))
    } else if has("ira") || has("rollover") {
        Some(("retirement", "IRA"))
    } else if has("401k") || has("401(k)") || has("403b") || has("403(b)") {
        Some(("retirement", "401(k)"))
    } else if has("hsa") || has("health savings") {
        Some(("investment", "HSA"))
    } else if has("brokerage") || has("investment") {
        Some(("investment", "brokerage"))
    } else if has("savings") || has("sav") || has("money market") || has("mmda") {
        Some(("savings", "savings"))
    } else if has("checking") || has("chk") || has("dda") {
        Some(("checking", "checking"))
    } else {
        None
    }
}

/// The lender a payment line pays a loan to ("Carrington Ms Payment" -> Carrington Mortgage,
/// "Keybank Mortgage Pmt" -> KeyBank): a lender in the directory, or a bank the line names
/// beside a loan word.
pub fn loan_payee(line: &str) -> Option<&'static Biller> {
    let low = line.to_lowercase();
    let loan_word = [
        "mortgage",
        "mtg",
        "home loan",
        "heloc",
        "loan pmt",
        "loan payment",
    ]
    .iter()
    .any(|w| low.contains(w));
    let mut best: Option<(usize, &'static Biller)> = None;
    for b in BILLERS.iter() {
        let fits = b.sector == Sector::Loan || (loan_word && b.sector == Sector::Bank);
        if !fits {
            continue;
        }
        for a in b.aliases {
            if let Some(at) = whole_word(&low, a) {
                if best.is_none_or(|(p, _)| at < p) {
                    best = Some((at, b));
                }
            }
        }
    }
    best.map(|(_, b)| b)
}

/// Who a payment line pays when it isn't a move between your own accounts: a card company
/// ("Payment to American Express"), a bank's card ("Bank Of America ******5108", "Chase Credit
/// Crd Epay"), or a bank paid by name with nothing more said ("First Tech Federal Cred P"),
/// which is a card or loan there. Gives the company, the last four digits when printed, and
/// whether it is surely a card. Money moved with a transfer word is `counterparty`'s instead.
pub fn card_payee(line: &str) -> Option<(&'static Biller, Option<String>, bool)> {
    let low = line.to_lowercase();
    let card_word = ["card", "crd", "cc pmt", "credit pmt"]
        .iter()
        .any(|w| whole_word(&low, w).is_some());
    let first = |sector: Sector| {
        let mut best: Option<(usize, &'static Biller)> = None;
        for b in BILLERS.iter().filter(|b| b.sector == sector) {
            for a in b.aliases.iter().chain(line_aliases(b.name)) {
                if let Some(at) = whole_word(&low, a) {
                    if best.is_none_or(|(p, _)| at < p) {
                        best = Some((at, b));
                    }
                }
            }
        }
        best
    };
    if let Some((_, b)) = first(Sector::Card) {
        return Some((b, masked_last4(line), true));
    }
    let transfer = [
        "wire",
        "tfr",
        "transfer",
        "transferred",
        "xfer",
        "zelle",
        "to bank",
        "from bank",
        "deposit",
        "atm",
        "withdrawal",
        "check",
    ]
    .iter()
    .any(|w| whole_word(&low, w).is_some());
    if transfer {
        return None;
    }
    let (at, bank) = first(Sector::Bank)?;
    let last4 = masked_last4(line);
    let paying = [
        "payment", "pmt", "epay", "autopay", "bill pay", "billpay", "loan",
    ]
    .iter()
    .any(|w| whole_word(&low, w).is_some());
    // Named first on the line, the bank is who was paid ("First Tech Federal Cred P").
    let leads = low[..at].trim().is_empty();
    (card_word || last4.is_some() || paying || leads).then_some((
        bank,
        last4.clone(),
        card_word || last4.is_some(),
    ))
}

/// The last four digits of a masked account number in a line ("******2103" -> "2103").
fn masked_last4(l: &str) -> Option<String> {
    let b = l.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if matches!(b[i], b'*' | b'x' | b'X' | b'.') {
            let start = i;
            while i < b.len() && b[i] == b[start] {
                i += 1;
            }
            let digits: String = l[i..].chars().take_while(|c| c.is_ascii_digit()).collect();
            // Dots also lead amounts ("Total....1,234.56"): only a number that ends there.
            let ends = l[i + digits.len()..]
                .chars()
                .next()
                .is_none_or(|c| !matches!(c, '.' | ',') && !c.is_ascii_digit());
            if i - start >= 3 && digits.len() >= 3 && (b[start] != b'.' || ends) {
                return Some(digits[digits.len().saturating_sub(4)..].to_string());
            }
        } else {
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_full_name_from_an_alias_or_web_address() {
        assert_eq!(
            find("Pay online at pse.com").unwrap().name,
            "Puget Sound Energy"
        );
        assert_eq!(
            find("PG&E Energy Statement").unwrap().name,
            "Pacific Gas and Electric"
        );
        assert_eq!(find("JPMorgan Chase Bank, N.A.").unwrap().name, "Chase");
    }

    #[test]
    fn the_company_nearest_the_top_wins() {
        let t = "Puget Sound Energy\nAmount due 120.00\nPay with your Chase card";
        assert_eq!(find(t).unwrap().name, "Puget Sound Energy");
    }

    #[test]
    fn the_other_side_of_a_transfer_is_its_bank_and_number() {
        let (b, l) =
            counterparty("Wire Tfr To Bank Wd00000001 Wells Fargo Bank, Na ******2103").unwrap();
        assert_eq!((b.name, l.as_deref()), ("Wells Fargo", Some("2103")));
        let (b, l) = counterparty("Bank Of America ******5108").unwrap();
        assert_eq!((b.name, l.as_deref()), ("Bank of America", Some("5108")));
        assert!(counterparty("Deposit Microsoft Edipayment").is_none());
        let (b, _) =
            counterparty("Wire Tfr To Bank WD1 BANC OF CALIFORNIA WELLS FARGO BANK, NA ******9999")
                .unwrap();
        assert_eq!(b.name, "Wells Fargo");
        assert!(counterparty("Wells Fargo Advisors research").is_none());
    }

    #[test]
    fn money_in_or_out_names_the_other_side_and_its_kind() {
        // Money in from a Vanguard 529 (VGI is Vanguard's short name in lines).
        let line = "Deposit Vgi 529 Ach Deposit";
        assert_eq!(counterparty(line).unwrap().0.name, "Vanguard");
        assert_eq!(account_kind_hint(line), Some(("investment", "529")));
        let (b, l) = counterparty("Transfer From Chase Checking xxxx4421").unwrap();
        assert_eq!((b.name, l.as_deref()), ("Chase", Some("4421")));
        assert_eq!(
            account_kind_hint("Transfer From Chase Checking xxxx4421"),
            Some(("checking", "checking"))
        );
        assert_eq!(
            counterparty("Schwab Roth IRA Xfer ...7788").unwrap().0.name,
            "Charles Schwab"
        );
        assert_eq!(
            counterparty("Schwab Roth IRA Xfer ...7788")
                .unwrap()
                .1
                .as_deref(),
            Some("7788")
        );
        assert_eq!(
            account_kind_hint("Schwab Roth IRA Xfer ...7788"),
            Some(("retirement", "Roth IRA"))
        );
        assert_eq!(
            counterparty("ACH Debit KeyBank NA savings").unwrap().0.name,
            "KeyBank"
        );
        assert_eq!(
            counterparty("BofA Online Pmt ****5108").unwrap().0.name,
            "Bank of America"
        );
        // A bank's name with no money moving is not a transfer.
        assert!(counterparty("Vanguard 500 Index Admiral").is_none());
        assert!(counterparty("Dividend Received Vgi Total Stock").is_none());
        // The short names stay out of telling who sent a statement.
        assert!(find("Chase the dream\nWelcome").is_none());
    }

    #[test]
    fn a_card_payment_names_its_card() {
        let (b, l, card) = card_payee("Bank Of America ******5108").unwrap();
        assert_eq!(
            (b.name, l.as_deref(), card),
            ("Bank of America", Some("5108"), true)
        );
        // A bank paid by name alone: a card or loan there, not yet known which.
        let (b, l, card) = card_payee("First Tech Federal Cred P").unwrap();
        assert_eq!(
            (b.name, l, card),
            ("First Tech Federal Credit Union", None, false)
        );
        assert_eq!(
            card_payee("Bank Of America Bill Payment").unwrap().0.name,
            "Bank of America"
        );
        assert!(card_payee("Chase transfer").is_none());
        assert!(card_payee("Atm Withdrawal Chase Bank").is_none());
        assert!(card_payee("Coffee at the Chase Center").is_none());
        assert_eq!(
            card_payee("Payment to American Express").unwrap().0.name,
            "American Express"
        );
        assert!(card_payee("Wire Tfr To Bank Wells Fargo Bank, Na ******2103").is_none());
        assert!(card_payee("Deposit Microsoft Edipayment").is_none());
        assert_eq!(card_payee("Chase Credit Crd Epay").unwrap().0.name, "Chase");
        assert_eq!(
            card_payee("Amex Epayment Ach Pmt").unwrap().0.name,
            "American Express"
        );
        assert!(card_payee("Deposit Vgi 529 Ach Deposit").is_none());
    }

    #[test]
    fn a_loan_payment_names_its_lender() {
        assert_eq!(
            loan_payee("Carrington Ms Payment").unwrap().name,
            "Carrington Mortgage"
        );
        assert_eq!(
            loan_payee("Keybank Mortgage Pmt 123").unwrap().name,
            "KeyBank"
        );
        assert!(loan_payee("Keybank Transfer").is_none());
        assert!(loan_payee("Deposit Microsoft Edipayment").is_none());
    }

    #[test]
    fn short_names_match_only_as_whole_words() {
        assert!(find("abcbs xusaay").is_none());
        assert_eq!(find("USAA Federal Savings Bank").unwrap().name, "USAA");
    }

    #[test]
    fn a_bank_named_only_as_where_money_went_is_not_the_issuer() {
        // A Fidelity statement whose only bank name is a wire's destination (made-up numbers).
        let t = "INVESTMENT REPORT\nJanuary 1, 2026 - January 31, 2026\n\n Account # X00-001234\nSAM SAMPLE - JOINT WROS\nBeginning Account Value $1,000.00\n\nWithdrawals\n\nDate Reference Description Amount\n01/12  Wire Tfr To Bank  WD00000001\nBANC OF CALIFORNIA\nWELLS FARGO BANK, NA ******9999 \n -$500.00\n\nTotal Withdrawals -$500.00\n\nPlease refer to Help/Glossary on\nFidelity.com for additional information.";
        assert_eq!(find(t).unwrap().name.split(' ').next(), Some("Fidelity"));
        // With no other name, no issuer rather than the wrong one.
        let only_wire = t.replace("Fidelity.com", "our website");
        assert!(find(&only_wire).is_none());
    }

    #[test]
    fn transfers_and_payments_name_the_other_side() {
        assert!(find("01/05 ACH transfer from Chase Bank 1,000.00").is_none());
        assert!(find("Payment to American Express").is_none());
        assert_eq!(
            find("JPMorgan Chase Bank, N.A.\nPayment from Wells Fargo xxxx1234")
                .unwrap()
                .name,
            "Chase"
        );
        assert!(has_masked_number("WELLS FARGO BANK, NA ******2103"));
        assert!(has_masked_number("acct ...5678"));
        assert!(!has_masked_number("Total ... 12"));
        assert!(!has_masked_number("Exxx 1234"));
    }

    #[test]
    fn unknown_text_finds_nothing() {
        assert!(find("Bob's Lawn Care").is_none());
    }

    #[test]
    fn every_entry_is_well_formed() {
        for b in BILLERS {
            assert!(!b.name.is_empty());
            for a in b.aliases {
                assert_eq!(*a, a.to_lowercase(), "{}", b.name);
                assert!(a.len() >= 3, "{a}");
            }
        }
        assert_eq!(Sector::Utility.document(), "bill");
        assert_eq!(Sector::Card.document(), "statement");
    }
}
