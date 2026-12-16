//! The estate documents checklist: which papers each person has (a will, powers of attorney,
//! beneficiary forms and so on), when they were last looked at and where they are kept, plus a
//! will worksheet to take to an attorney or a will-writing service.
//!
//! Golden does not write legal documents. It keeps track of them and of the choices behind them.
use crate::App;
use serde::{Deserialize, Serialize};

const KEY: &str = "estate_documents";
const MAX_ENTRIES: usize = 300;
const MAX_TEXT: usize = 2000;
pub const STATUSES: [&str; 5] = ["", "have", "update", "missing", "na"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EstateDoc {
    /// The kind of document, such as "will" or "hipaa".
    pub kind: String,
    /// The person it belongs to (their name), or "" for the household.
    pub person: String,
    /// "" not answered yet, "have", "update" (needs updating), "missing" or "na" (not needed).
    pub status: String,
    /// When it was signed or last reviewed, YYYY-MM-DD or YYYY-MM.
    pub reviewed: String,
    /// Where the original is kept.
    pub kept: String,
    /// Who drew it up or holds a copy.
    pub contact: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WillPlan {
    pub person: String,
    pub executor: String,
    pub backup_executor: String,
    pub guardian: String,
    pub backup_guardian: String,
    /// Particular things to particular people, one per line.
    pub gifts: String,
    /// Who gets everything else.
    pub rest: String,
    pub wishes: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EstateDocs {
    pub docs: Vec<EstateDoc>,
    pub wills: Vec<WillPlan>,
}

fn too_long(s: &str) -> bool {
    s.chars().count() > MAX_TEXT
}

fn check(d: &EstateDocs) -> Result<(), String> {
    if d.docs.len() > MAX_ENTRIES || d.wills.len() > MAX_ENTRIES {
        return Err(format!("Keep at most {MAX_ENTRIES} entries."));
    }
    for e in &d.docs {
        if e.kind.trim().is_empty() {
            return Err("Each document needs a kind.".into());
        }
        if !STATUSES.contains(&e.status.as_str()) {
            return Err(format!("\"{}\" is not a status Golden knows.", e.status));
        }
        if !e.reviewed.is_empty() && !valid_date(&e.reviewed) {
            return Err(format!(
                "\"{}\" is not a date. Use a year and month, such as 2021-05.",
                e.reviewed
            ));
        }
        if [&e.kind, &e.person, &e.kept, &e.contact, &e.note]
            .iter()
            .any(|s| too_long(s))
        {
            return Err(format!("Keep each note under {MAX_TEXT} characters."));
        }
    }
    for w in &d.wills {
        if [
            &w.person,
            &w.executor,
            &w.backup_executor,
            &w.guardian,
            &w.backup_guardian,
            &w.gifts,
            &w.rest,
            &w.wishes,
        ]
        .iter()
        .any(|s| too_long(s))
        {
            return Err(format!("Keep each answer under {MAX_TEXT} characters."));
        }
    }
    Ok(())
}

/// YYYY-MM or YYYY-MM-DD with a real month (and day).
fn valid_date(s: &str) -> bool {
    let full = if s.len() == 7 {
        format!("{s}-01")
    } else {
        s.to_string()
    };
    chrono::NaiveDate::parse_from_str(&full, "%Y-%m-%d").is_ok()
}

impl App {
    /// The saved checklist and will worksheets; empty until something is saved.
    pub fn estate_documents(&self) -> Result<EstateDocs, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => serde_json::from_str(&s).map_err(|e| e.to_string()),
            None => Ok(EstateDocs::default()),
        }
    }

    /// Replace the checklist. Each (kind, person) is kept once; the last one wins.
    pub fn save_estate_documents(&self, mut docs: EstateDocs) -> Result<EstateDocs, String> {
        for e in docs.docs.iter_mut() {
            e.kind = e.kind.trim().to_string();
            e.person = e.person.trim().to_string();
            e.reviewed = e.reviewed.trim().to_string();
        }
        let mut seen = std::collections::HashSet::new();
        docs.docs.reverse();
        docs.docs
            .retain(|e| seen.insert((e.kind.clone(), e.person.clone())));
        docs.docs.reverse();
        let mut seen = std::collections::HashSet::new();
        docs.wills.reverse();
        docs.wills
            .retain(|w| seen.insert(w.person.trim().to_string()));
        docs.wills.reverse();
        check(&docs)?;
        let s = serde_json::to_string(&docs).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &s).map_err(|e| e.to_string())?;
        Ok(docs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(kind: &str, person: &str, status: &str) -> EstateDoc {
        EstateDoc {
            kind: kind.into(),
            person: person.into(),
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn saves_and_reads_back_keeping_the_last_of_each_kind_and_person() {
        let app = App::in_memory().unwrap();
        assert_eq!(app.estate_documents().unwrap(), EstateDocs::default());
        let saved = app
            .save_estate_documents(EstateDocs {
                docs: vec![
                    doc("will", "Alex", "missing"),
                    doc(" will ", "Alex", "have"),
                    doc("will", "Sam", "update"),
                ],
                wills: vec![WillPlan {
                    person: "Alex".into(),
                    executor: "Sam".into(),
                    ..Default::default()
                }],
            })
            .unwrap();
        assert_eq!(saved.docs.len(), 2);
        assert_eq!(saved.docs[0].status, "have");
        assert_eq!(app.estate_documents().unwrap(), saved);
    }

    #[test]
    fn refuses_unknown_statuses_bad_dates_and_long_text() {
        let app = App::in_memory().unwrap();
        let bad = |d: EstateDoc| {
            app.save_estate_documents(EstateDocs {
                docs: vec![d],
                wills: vec![],
            })
        };
        assert!(bad(doc("will", "", "maybe")).is_err());
        assert!(bad(doc("", "", "have")).is_err());
        let mut d = doc("will", "", "have");
        d.reviewed = "2021-13".into();
        assert!(bad(d.clone()).is_err());
        d.reviewed = "2021-05".into();
        assert!(bad(d.clone()).is_ok());
        d.reviewed = "2021-05-31".into();
        assert!(bad(d.clone()).is_ok());
        d.note = "x".repeat(MAX_TEXT + 1);
        assert!(bad(d).is_err());
    }
}
