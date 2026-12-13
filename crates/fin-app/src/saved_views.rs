//! Saved views (CF-04): a Transactions search with its filters, kept under a name and opened
//! from the Transactions page or the command palette. Words starting with "-" leave lines out.
use crate::App;
use serde::{Deserialize, Serialize};

const KEY: &str = "saved_views";
const MAX_VIEWS: usize = 30;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedView {
    pub name: String,
    /// Search words; "-word" leaves out lines that have it.
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub only_uncategorized: bool,
    /// "all", "personal" or "business".
    #[serde(default)]
    pub side: String,
    /// The last N days up to today, or else the fixed `from`/`to` dates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl App {
    pub fn saved_views(&self) -> Result<Vec<SavedView>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => {
                serde_json::from_str(&s).map_err(|e| format!("saved views are unreadable: {e}"))
            }
            None => Ok(vec![]),
        }
    }

    /// Save a view, replacing one with the same name.
    pub fn save_view(&self, view: SavedView) -> Result<Vec<SavedView>, String> {
        self.require_edit()?;
        let name = view.name.trim().to_string();
        if name.is_empty() {
            return Err("Give the view a name.".into());
        }
        let day = |s: &Option<String>| {
            s.as_deref()
                .map(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
                .unwrap_or(true)
        };
        if view.days.is_none() && (view.from.is_none() || view.to.is_none()) {
            return Err("A view needs a number of days or both dates.".into());
        }
        if !day(&view.from) || !day(&view.to) {
            return Err("Dates must be YYYY-MM-DD.".into());
        }
        let mut views = self.saved_views()?;
        views.retain(|v| !v.name.eq_ignore_ascii_case(&name));
        if views.len() >= MAX_VIEWS {
            return Err(format!("Keep it to {MAX_VIEWS} saved views or fewer."));
        }
        views.push(SavedView {
            name,
            query: view.query.trim().to_string(),
            ..view
        });
        views.sort_by_key(|v| v.name.to_lowercase());
        self.store_views(&views)?;
        Ok(views)
    }

    pub fn delete_view(&self, name: &str) -> Result<Vec<SavedView>, String> {
        self.require_edit()?;
        let mut views = self.saved_views()?;
        views.retain(|v| !v.name.eq_ignore_ascii_case(name.trim()));
        self.store_views(&views)?;
        Ok(views)
    }

    fn store_views(&self, views: &[SavedView]) -> Result<(), String> {
        let json = serde_json::to_string(views).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &json).map_err(|e| e.to_string())
    }
}
