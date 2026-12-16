//! The Overview dashboard: which widgets show, in which of two columns, in what order, and
//! each widget's own small settings (such as a chart's range). Kept in the database so it
//! travels with backups. The app owns the list of widgets; this only checks the shape.
use crate::App;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const KEY: &str = "dashboard.layout";
const MAX_WIDGETS: usize = 40;
const MAX_KEY: usize = 40;
const MAX_SETTINGS_BYTES: usize = 2048;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WidgetPlace {
    pub key: String,
    /// 0 is the left (wide) column, 1 the right.
    #[serde(default)]
    pub column: u8,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub settings: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DashboardLayout {
    #[serde(default)]
    pub version: u32,
    /// In order: each column shows its widgets in the order they appear here.
    #[serde(default)]
    pub widgets: Vec<WidgetPlace>,
}

fn check(layout: &DashboardLayout) -> Result<(), String> {
    if layout.widgets.len() > MAX_WIDGETS {
        return Err(format!("Keep it to {MAX_WIDGETS} widgets or fewer."));
    }
    let mut seen = std::collections::HashSet::new();
    for w in &layout.widgets {
        let ok = !w.key.is_empty()
            && w.key.len() <= MAX_KEY
            && w.key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !ok {
            return Err("A widget name is not valid.".into());
        }
        if !seen.insert(w.key.as_str()) {
            return Err(format!("The widget {} is listed twice.", w.key));
        }
        if w.column > 1 {
            return Err("The dashboard has two columns.".into());
        }
        let size = serde_json::to_string(&w.settings)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if size > MAX_SETTINGS_BYTES {
            return Err(format!("The settings for {} are too large.", w.key));
        }
    }
    Ok(())
}

impl App {
    /// The saved layout, or an empty one (the app then lays out its defaults).
    pub fn dashboard_layout(&self) -> Result<DashboardLayout, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => Ok(serde_json::from_str(&s).unwrap_or_default()),
            None => Ok(DashboardLayout::default()),
        }
    }

    /// Save the layout. Allowed after the trial too: it only changes how the screen looks.
    pub fn save_dashboard_layout(
        &self,
        layout: &DashboardLayout,
    ) -> Result<DashboardLayout, String> {
        check(layout)?;
        let json = serde_json::to_string(layout).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &json).map_err(|e| e.to_string())?;
        Ok(layout.clone())
    }
}

/// Spending day by day through this month, next to the same days of last month, for the
/// Overview's "this month vs last month" chart. Totals are running sums in cents.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpendingPace {
    /// First day of this month and of last month (YYYY-MM-DD).
    pub this_month: String,
    pub last_month: String,
    /// Running spending for each day of this month up to and including `today`.
    pub this_days: Vec<i64>,
    /// Running spending for every day of last month.
    pub last_days: Vec<i64>,
    /// Spent this month so far, and by the same day last month.
    pub this_total: i64,
    pub last_same_day: i64,
    pub last_total: i64,
}

fn running(
    app: &App,
    first: chrono::NaiveDate,
    last: chrono::NaiveDate,
) -> Result<Vec<i64>, String> {
    let by_day: std::collections::HashMap<String, i64> = app
        .db
        .daily_spending(first, last)
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();
    let mut out = Vec::new();
    let mut sum = 0i64;
    let mut d = first;
    while d <= last {
        sum += by_day.get(&d.to_string()).copied().unwrap_or(0).max(0);
        out.push(sum);
        d = d.succ_opt().ok_or("bad date")?;
    }
    Ok(out)
}

impl App {
    pub fn spending_pace(&self, today: chrono::NaiveDate) -> Result<SpendingPace, String> {
        use chrono::Datelike;
        let first = today.with_day(1).ok_or("bad date")?;
        let last_end = first.pred_opt().ok_or("bad date")?;
        let last_first = last_end.with_day(1).ok_or("bad date")?;
        let this_days = running(self, first, today)?;
        let last_days = running(self, last_first, last_end)?;
        let n = this_days.len().min(last_days.len());
        Ok(SpendingPace {
            this_month: first.to_string(),
            last_month: last_first.to_string(),
            this_total: *this_days.last().unwrap_or(&0),
            last_same_day: if n == 0 { 0 } else { last_days[n - 1] },
            last_total: *last_days.last().unwrap_or(&0),
            this_days,
            last_days,
        })
    }

    pub fn spending_pace_str(&self, today: &str) -> Result<SpendingPace, String> {
        self.spending_pace(crate::parse_day(today)?)
    }
}
