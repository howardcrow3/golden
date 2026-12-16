//! The Golden folder: rename and file documents by what they contain, e.g.
//! `Statements/Fidelity/Brokerage 1094/2026/2026 January 31 Fidelity Brokerage 1094.pdf` or
//! `Bills/Puget Sound Energy/2026/2026 November 14 Puget Sound Energy Electric bill 5678.pdf`.
//! (Statements imported by hand into a chosen account keep their older
//! `Statements/<account>/<year>/2026-10-31 Chase Checking 4821 statement.pdf` form.)
use fin_core::NaiveDate;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementMeta {
    pub institution: String,
    /// "Checking", "Savings", "Credit card", "Brokerage", "Retirement", "Mortgage", "Paystub", "Tax form"...
    pub kind: String,
    pub last4: Option<String>,
    /// Last day covered by the statement; names the month.
    pub period_end: NaiveDate,
    pub extension: String,
}

/// Characters that are illegal in Windows or macOS file names, or just trouble.
fn clean(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    t.split_whitespace()
        // ".." and "." are never a name (and never a way out of the folder).
        .filter(|w| !w.chars().all(|c| c == '.'))
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches('.')
        .to_string()
}

/// "2026-10-31 Chase Checking 4821 statement.pdf"
pub fn file_name(m: &StatementMeta) -> String {
    let institution = clean(&m.institution);
    let kind = clean(&m.kind);
    // "Chase Checking" + "Checking" should not read "Chase Checking Checking".
    let kind_repeated =
        !kind.is_empty() && institution.to_lowercase().contains(&kind.to_lowercase());
    let mut parts = vec![m.period_end.format("%Y-%m-%d").to_string(), institution];
    if !kind_repeated {
        parts.push(kind);
    }
    if let Some(l) = &m.last4 {
        parts.push(clean(l));
    }
    parts.push("statement".into());
    let ext = m.extension.trim_start_matches('.').to_ascii_lowercase();
    format!(
        "{}.{}",
        parts
            .into_iter()
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        if ext.is_empty() { "pdf".into() } else { ext }
    )
}

/// Folder inside the Golden folder: `Statements`, the account, then the year.
pub fn folder(m: &StatementMeta) -> PathBuf {
    let name = clean(&m.institution);
    PathBuf::from("Statements")
        .join(if name.is_empty() {
            "Other".into()
        } else {
            name
        })
        .join(m.period_end.format("%Y").to_string())
}

/// What a document in the Golden folder is, for its name and place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocClass {
    Statement,
    Bill,
    Receipt,
    Paystub,
    /// W-2, 1099s, 1098, 1040, SSA-1099: the form's name goes in the file name.
    TaxForm(&'static str),
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocMeta {
    pub class: DocClass,
    /// Biller, bank, employer or shop; empty when unknown.
    pub company: String,
    /// "Electric", "Checking", "Credit card"...; may be empty.
    pub detail: String,
    pub last4: Option<String>,
    /// Statement or bill date; for tax forms only its year is used.
    pub date: Option<NaiveDate>,
    /// Tax year, when a tax form states one.
    pub year: Option<i32>,
    /// The name it came with, used when nothing better is known.
    pub original: String,
    pub extension: String,
}

/// A date as it reads at the front of a file name: "2026 January 31".
pub fn long_date(d: NaiveDate) -> String {
    d.format("%Y %B %-d").to_string()
}

/// "2026 January 31 Fidelity Brokerage 1094.pdf" (a statement: date, institution, account),
/// "2026 November 14 Puget Sound Energy Electric bill 5678.pdf", "2025 Microsoft W-2.pdf",
/// "2026 October 17 Trader Joe's receipt.jpg". A document Golden couldn't read keeps its own
/// name, with the date in front when known.
pub fn doc_file_name(m: &DocMeta) -> String {
    let company = clean(&m.company);
    let detail = clean(&m.detail);
    let detail_repeated =
        !detail.is_empty() && company.to_lowercase().contains(&detail.to_lowercase());
    let day = m.date.map(long_date);
    let ext = {
        let e = m.extension.trim_start_matches('.').to_ascii_lowercase();
        if e.is_empty() {
            "pdf".to_string()
        } else {
            e
        }
    };
    let original_stem = {
        let o = clean(&m.original);
        match o.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => o,
        }
    };
    let mut parts: Vec<String> = vec![];
    let mut push = |s: String| {
        if !s.is_empty() {
            parts.push(s)
        }
    };
    match m.class {
        DocClass::TaxForm(form) => {
            push(
                m.year
                    .or(m.date.map(|d| chrono::Datelike::year(&d)))
                    .map(|y| y.to_string())
                    .unwrap_or_default(),
            );
            push(company);
            push(form.to_string());
        }
        DocClass::Other if company.is_empty() => {
            push(day.unwrap_or_default());
            push(if original_stem.is_empty() {
                "document".into()
            } else {
                original_stem
            });
        }
        class => {
            push(day.unwrap_or_default());
            let no_company = company.is_empty();
            push(company);
            if !detail_repeated {
                push(detail);
            }
            let last4 = m
                .last4
                .as_ref()
                .filter(|l| !m.company.contains(l.as_str()))
                .map(|l| clean(l));
            match class {
                // A statement is named by its account: "2026 January 31 Fidelity Brokerage 1094".
                DocClass::Statement if last4.is_some() => push(last4.unwrap_or_default()),
                _ => {
                    let word = match class {
                        DocClass::Statement => "statement",
                        DocClass::Bill => "bill",
                        DocClass::Receipt => "receipt",
                        DocClass::Paystub => "paystub",
                        _ => "document",
                    };
                    // "statement pages 1-14" already says what it is.
                    if !m.detail.to_lowercase().contains(word) {
                        push(word.to_string());
                    }
                    push(last4.unwrap_or_default());
                }
            }
            if no_company && !original_stem.is_empty() {
                push(format!("({original_stem})"));
            }
        }
    }
    format!("{}.{ext}", parts.join(" "))
}

/// Where a document goes inside the Golden folder: `Bills/<company>/<year>`,
/// `Statements/<institution>/<account>/<year>` (the account is its kind and last four digits,
/// "Brokerage 1094"; without the digits, `Statements/<institution>/<year>`), `Receipts/<year>`, `Paystubs/<year>`, `Tax/<year>` or
/// `Other/<year>`. Undated documents go in an `Undated` folder in place of the year.
pub fn doc_folder(m: &DocMeta) -> PathBuf {
    let year = match m.class {
        DocClass::TaxForm(_) => m.year.or(m.date.map(|d| chrono::Datelike::year(&d))),
        _ => m.date.map(|d| chrono::Datelike::year(&d)),
    }
    .map(|y| y.to_string())
    .unwrap_or_else(|| "Undated".into());
    let company = {
        let c = clean(&m.company);
        if c.is_empty() {
            "Other".to_string()
        } else {
            c
        }
    };
    match m.class {
        DocClass::Bill => PathBuf::from("Bills").join(company).join(year),
        DocClass::Statement => {
            let base = PathBuf::from("Statements").join(company);
            match m.last4.as_deref().map(clean).filter(|l| !l.is_empty()) {
                Some(l) => {
                    let detail = clean(&m.detail);
                    let account = if detail.is_empty() {
                        l
                    } else {
                        format!("{detail} {l}")
                    };
                    base.join(account).join(year)
                }
                None => base.join(year),
            }
        }
        DocClass::Receipt => PathBuf::from("Receipts").join(year),
        DocClass::Paystub => PathBuf::from("Paystubs").join(year),
        DocClass::TaxForm(_) => PathBuf::from("Tax").join(year),
        DocClass::Other => PathBuf::from("Other").join(year),
    }
}

/// A path that does not collide with `existing` (compared case-insensitively, as macOS and
/// Windows file systems do): appends " (2)", " (3)"...
pub fn unique_path(rel: PathBuf, existing: &HashSet<String>) -> PathBuf {
    let taken = |p: &PathBuf| {
        existing
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&p.to_string_lossy().replace('\\', "/")))
    };
    let norm = |p: &PathBuf| PathBuf::from(p.to_string_lossy().replace('\\', "/"));
    if !taken(&norm(&rel)) {
        return rel;
    }
    let stem = rel.file_stem().unwrap().to_string_lossy().to_string();
    let ext = rel
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for n in 2.. {
        let cand = rel.with_file_name(format!("{stem} ({n}){ext}"));
        if !taken(&norm(&cand)) {
            return cand;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> StatementMeta {
        StatementMeta {
            institution: "Chase".into(),
            kind: "Checking".into(),
            last4: Some("4821".into()),
            period_end: NaiveDate::from_ymd_opt(2026, 10, 31).unwrap(),
            extension: "PDF".into(),
        }
    }

    #[test]
    fn does_not_repeat_the_kind_when_the_account_name_has_it() {
        let m = StatementMeta {
            institution: "Chase Checking".into(),
            ..meta()
        };
        assert_eq!(
            file_name(&m),
            "2026-10-31 Chase Checking 4821 statement.pdf"
        );
    }

    #[test]
    fn names_by_contents() {
        assert_eq!(
            file_name(&meta()),
            "2026-10-31 Chase Checking 4821 statement.pdf"
        );
        assert_eq!(
            folder(&meta()),
            PathBuf::from("Statements").join("Chase").join("2026")
        );
    }

    #[test]
    fn missing_last4_and_extension() {
        let mut m = meta();
        m.last4 = None;
        m.extension = String::new();
        assert_eq!(file_name(&m), "2026-10-31 Chase Checking statement.pdf");
    }

    #[test]
    fn illegal_characters_are_removed() {
        let mut m = meta();
        m.institution = "AT&T / Bank: \"Main\"".into();
        assert_eq!(
            file_name(&m),
            "2026-10-31 AT&T Bank Main Checking 4821 statement.pdf"
        );
    }

    #[test]
    fn collisions_get_a_counter() {
        let rel = folder(&meta()).join(file_name(&meta()));
        let mut existing = HashSet::new();
        assert_eq!(unique_path(rel.clone(), &existing), rel);
        existing.insert(
            "Statements/Chase/2026/2026-10-31 Chase Checking 4821 statement.pdf".to_string(),
        );
        let p2 = unique_path(rel.clone(), &existing);
        assert!(p2.to_string_lossy().ends_with("statement (2).pdf"));
        existing.insert(p2.to_string_lossy().replace('\\', "/"));
        assert!(unique_path(rel, &existing)
            .to_string_lossy()
            .ends_with("statement (3).pdf"));
    }

    #[test]
    fn collision_check_ignores_case() {
        let rel = folder(&meta()).join(file_name(&meta()));
        let mut existing = HashSet::new();
        existing.insert(
            "statements/chase/2026/2026-10-31 CHASE CHECKING 4821 STATEMENT.PDF".to_string(),
        );
        assert!(unique_path(rel, &existing)
            .to_string_lossy()
            .contains("(2)"));
    }

    fn doc(class: DocClass) -> DocMeta {
        DocMeta {
            class,
            company: "Puget Sound Energy".into(),
            detail: "Electric".into(),
            last4: Some("5678".into()),
            date: NaiveDate::from_ymd_opt(2026, 11, 14),
            year: None,
            original: "Scan 12.pdf".into(),
            extension: "PDF".into(),
        }
    }

    #[test]
    fn a_bill_is_named_by_biller_and_date_and_filed_by_biller_and_year() {
        let m = doc(DocClass::Bill);
        assert_eq!(
            doc_file_name(&m),
            "2026 November 14 Puget Sound Energy Electric bill 5678.pdf"
        );
        assert_eq!(
            doc_folder(&m),
            PathBuf::from("Bills")
                .join("Puget Sound Energy")
                .join("2026")
        );
    }

    #[test]
    fn tax_forms_receipts_and_paystubs_have_their_own_folders() {
        let mut w2 = doc(DocClass::TaxForm("W-2"));
        w2.company = "Microsoft".into();
        w2.year = Some(2025);
        w2.date = NaiveDate::from_ymd_opt(2026, 1, 31);
        assert_eq!(doc_file_name(&w2), "2025 Microsoft W-2.pdf");
        assert_eq!(doc_folder(&w2), PathBuf::from("Tax").join("2025"));
        let mut r = doc(DocClass::Receipt);
        r.company = "Trader Joe's".into();
        r.detail = String::new();
        r.last4 = None;
        r.extension = "jpg".into();
        assert_eq!(
            doc_file_name(&r),
            "2026 November 14 Trader Joe's receipt.jpg"
        );
        assert_eq!(doc_folder(&r), PathBuf::from("Receipts").join("2026"));
        assert_eq!(
            doc_folder(&doc(DocClass::Paystub)),
            PathBuf::from("Paystubs").join("2026")
        );
    }

    #[test]
    fn unknown_documents_keep_their_own_name() {
        let mut m = doc(DocClass::Other);
        m.company = String::new();
        m.date = None;
        assert_eq!(doc_file_name(&m), "Scan 12.pdf");
        assert_eq!(doc_folder(&m), PathBuf::from("Other").join("Undated"));
        let mut b = doc(DocClass::Bill);
        b.company = String::new();
        b.detail = String::new();
        b.last4 = None;
        assert_eq!(doc_file_name(&b), "2026 November 14 bill (Scan 12).pdf");
        assert_eq!(
            doc_folder(&b),
            PathBuf::from("Bills").join("Other").join("2026")
        );
    }

    #[test]
    fn a_statement_is_named_by_date_institution_and_account_and_filed_by_account() {
        let m = DocMeta {
            class: DocClass::Statement,
            company: "Fidelity".into(),
            detail: "Brokerage".into(),
            last4: Some("1094".into()),
            date: NaiveDate::from_ymd_opt(2026, 1, 31),
            year: None,
            original: "Statement01312026.pdf".into(),
            extension: "pdf".into(),
        };
        assert_eq!(
            doc_file_name(&m),
            "2026 January 31 Fidelity Brokerage 1094.pdf"
        );
        assert_eq!(
            doc_folder(&m),
            PathBuf::from("Statements")
                .join("Fidelity")
                .join("Brokerage 1094")
                .join("2026")
        );
        // Pages of a statement that belong to no one account (the summary, the notices).
        let summary = DocMeta {
            detail: "statement pages 1-14".into(),
            last4: None,
            ..m.clone()
        };
        assert_eq!(
            doc_file_name(&summary),
            "2026 January 31 Fidelity statement pages 1-14.pdf"
        );
        assert_eq!(
            doc_folder(&summary),
            PathBuf::from("Statements").join("Fidelity").join("2026")
        );
        assert_eq!(
            long_date(NaiveDate::from_ymd_opt(2026, 4, 2).unwrap()),
            "2026 April 2"
        );
    }

    #[test]
    fn names_never_carry_path_characters() {
        let mut m = doc(DocClass::Bill);
        m.company = "../../etc/AT&T: \\Wireless".into();
        let name = doc_file_name(&m);
        assert!(!name.contains('/') && !name.contains('\\') && !name.contains(':'));
        let f = doc_folder(&m);
        assert_eq!(f.components().count(), 3);
        assert!(!f.to_string_lossy().contains(".."));
    }
}
