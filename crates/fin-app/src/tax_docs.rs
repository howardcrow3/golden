//! Figures for the tax estimate read from tax forms in the vault: the gains on each 1099-B
//! (or consolidated 1099) for a year.
use crate::App;
use serde::Serialize;

/// One form's gains.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FormGains {
    pub document_id: i64,
    pub name: String,
    pub short_term_cents: i64,
    pub long_term_cents: i64,
}

/// Every 1099-B's gains for a tax year, and their totals.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct YearGains {
    pub year: i32,
    pub short_term_cents: i64,
    pub long_term_cents: i64,
    pub forms: Vec<FormGains>,
}

impl App {
    /// The gains on the tax forms in the vault for `year`.
    pub fn gains_from_documents(&self, year: i32) -> Result<YearGains, String> {
        let mut out = YearGains {
            year,
            ..Default::default()
        };
        for d in self.vault_list("")? {
            if d.year != Some(year) {
                continue;
            }
            let get = |l: &str| d.fields.iter().find(|f| f.label == l).map(|f| f.cents);
            let (st, lt) = (get("Short-term gain"), get("Long-term gain"));
            if st.is_none() && lt.is_none() {
                continue;
            }
            let f = FormGains {
                document_id: d.id,
                name: d.name.clone(),
                short_term_cents: st.unwrap_or(0),
                long_term_cents: lt.unwrap_or(0),
            };
            out.short_term_cents += f.short_term_cents;
            out.long_term_cents += f.long_term_cents;
            out.forms.push(f);
        }
        Ok(out)
    }
}
