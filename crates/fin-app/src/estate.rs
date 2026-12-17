//! The estate report for the plan being viewed: what the estate would hold in a chosen year
//! (the end of the plan by default), and how it splits between heirs, charity, taxes and costs.
//! Heirs come from Settings > Family (the children) unless the household names its own.
use crate::household::Household;
use crate::App;
use chrono::{Datelike, NaiveDate};
use fin_core::Money;
use fin_plan::estate_report::{self, EstateInput, EstateReport, Heir};
use fin_plan::params::Assumptions;
use serde::{Deserialize, Serialize};

/// Heirs and giving, saved with the household so each plan can differ.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstateRow {
    /// Empty means the children in Settings > Family share equally.
    #[serde(default)]
    pub heirs: Vec<HeirRow>,
    /// Share of the estate left to charity, in basis points (2000 is 20%).
    #[serde(default)]
    pub charity_bp: i32,
    /// Heirs' income tax rate on inherited pre-tax money; missing means 24%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heir_rate_bp: Option<i32>,
    /// Probate, legal and executor costs; missing means 2%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_bp: Option<i32>,
    /// Keep the home rather than sell it (no selling costs).
    #[serde(default)]
    pub keep_home: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeirRow {
    /// The child in Settings > Family this heir is, if any (their name follows the child's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_id: Option<String>,
    #[serde(default)]
    pub name: String,
    /// Relative share in basis points.
    pub share_bp: i32,
    /// "child", "grandchild" or "other".
    #[serde(default = "default_relation")]
    pub relation: String,
}

fn default_relation() -> String {
    "child".into()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EstateView {
    pub report: EstateReport,
    pub year: i32,
    /// The first person's age in that year.
    pub age: i32,
    pub first_year: i32,
    pub last_year: i32,
    pub first_age: i32,
    /// The settings in use, heirs filled in from the family when none are saved.
    pub settings: EstateRow,
    /// Whether the heirs are the family's children by default (nothing saved yet).
    pub heirs_from_family: bool,
    pub children: Vec<ChildOption>,
    pub has_home: bool,
    /// Two people in the plan: the report assumes the surviving spouse has also died.
    pub couple: bool,
    /// When the plan counts one partner's death (surviving partner), who dies and when; the
    /// report is then the survivor's estate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_death: Option<FirstDeath>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FirstDeath {
    pub who: String,
    pub year: i32,
    pub survivor: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChildOption {
    pub id: String,
    pub name: String,
    pub relation: String,
}

pub const DEFAULT_HEIR_RATE_BP: i32 = 2400;
pub const DEFAULT_ADMIN_BP: i32 = 200;
/// Mortgage balances are in dollars of their year; the report is in today's dollars.
const INFLATION: f64 = 0.025;

fn lineal(relation: &str) -> bool {
    matches!(relation, "child" | "grandchild" | "dependent")
}

fn child_relation(r: &str) -> String {
    if r == "grandchild" {
        "grandchild".into()
    } else {
        "child".into()
    }
}

/// The heirs in use: the saved list (names kept in step with the family), or every child
/// sharing equally.
pub fn heirs_of(h: &Household) -> (Vec<HeirRow>, bool) {
    let saved = h
        .estate
        .as_ref()
        .map(|e| e.heirs.clone())
        .unwrap_or_default();
    if saved.is_empty() {
        let n = h.children.len() as i32;
        let rows = h
            .children
            .iter()
            .map(|c| HeirRow {
                child_id: Some(c.id.clone()),
                name: c.name.clone(),
                share_bp: if n > 0 { 10_000 / n } else { 0 },
                relation: child_relation(c.relation()),
            })
            .collect();
        return (rows, true);
    }
    let rows = saved
        .into_iter()
        .filter_map(|mut r| {
            if let Some(id) = &r.child_id {
                // A child removed from the family is no longer an heir.
                let c = h.children.iter().find(|c| &c.id == id)?;
                r.name = c.name.clone();
            }
            Some(r)
        })
        .collect();
    (rows, false)
}

pub fn validate(row: &EstateRow) -> Result<(), String> {
    if !(0..=10_000).contains(&row.charity_bp) {
        return Err("The gift to charity should be between 0% and 100% of the estate.".into());
    }
    if row.heir_rate_bp.is_some_and(|r| !(0..=5_000).contains(&r)) {
        return Err("The heirs' tax rate should be between 0% and 50%.".into());
    }
    if row.admin_bp.is_some_and(|r| !(0..=2_000).contains(&r)) {
        return Err("Estate costs should be between 0% and 20%.".into());
    }
    if row.heirs.len() > 50 {
        return Err("Name at most 50 heirs.".into());
    }
    for heir in &row.heirs {
        if !(0..=10_000).contains(&heir.share_bp) {
            return Err("Each heir's share should be between 0% and 100%.".into());
        }
        if heir.child_id.is_none() && heir.name.trim().is_empty() {
            return Err("Give each heir a name.".into());
        }
        if !matches!(heir.relation.as_str(), "child" | "grandchild" | "other") {
            return Err("An heir is a child, a grandchild or someone else.".into());
        }
    }
    Ok(())
}

/// What the estate report says when the person has not set up a household yet.
pub const NOT_SET_UP: &str =
    "There is no estate to show yet. Set up your plan first: add your household and what you save, and this report fills in from that.";

impl App {
    /// The estate report for the plan being viewed, in `year` (the plan's last year if None).
    pub fn estate_report(&self, year: Option<i32>, today: NaiveDate) -> Result<EstateView, String> {
        // Until the person saves their own household, `household()` hands back a made-up example.
        // An estate worked out from it would be invented numbers shown as theirs.
        if !self.household_is_saved()? {
            return Err(NOT_SET_UP.into());
        }
        let h = self.viewed_household()?;
        let base = h.plan_input(today)?;
        let picks = h.picks.clone();
        let (plan, inputs) = fin_plan::scenario::resolve(&base, &Assumptions::defaults(), &picks)
            .map_err(|e| e.to_string())?;
        let proj = fin_plan::projection::project_constant(&plan, inputs.real_return);
        let (Some(first), Some(last)) = (proj.rows.first(), proj.rows.last()) else {
            return Err("The plan has no years to look at yet.".into());
        };
        let pick = year.unwrap_or(last.year).clamp(first.year, last.year);
        let row = proj
            .rows
            .iter()
            .find(|r| r.year == pick)
            .unwrap_or(last)
            .clone();
        let settings = h.estate.clone().unwrap_or_default();
        let (heirs, from_family) = heirs_of(&h);

        let years_on = (pick - today.year()).max(0);
        let (real, debts, selling) = match &h.home {
            Some(home) if home.sell_year.is_none_or(|y| y > pick) => {
                let owed = fin_plan::housing::balance_after(
                    Money::from_cents(home.mortgage_balance_cents),
                    home.mortgage_rate_bp as f64 / 10_000.0,
                    home.mortgage_years_left,
                    years_on,
                )
                .mul_rate(1.0 / (1.0 + INFLATION).powi(years_on));
                let selling = if settings.keep_home {
                    0.0
                } else {
                    home.selling_cost_bp as f64 / 10_000.0
                };
                (Money::from_cents(home.value_cents), owed, selling)
            }
            _ => (Money::ZERO, Money::ZERO, 0.0),
        };
        let input = EstateInput {
            year: pick,
            filing: plan.filing,
            state: plan.state_in(pick).to_string(),
            accounts: row.accounts,
            real_assets: real,
            debts,
            final_income_tax: row.income_tax,
            charity_share: settings.charity_bp as f64 / 10_000.0,
            heirs: heirs
                .iter()
                .map(|r| Heir {
                    name: r.name.clone(),
                    share: r.share_bp.max(0) as f64,
                    lineal: lineal(&r.relation),
                })
                .collect(),
            heir_rate: settings.heir_rate_bp.unwrap_or(DEFAULT_HEIR_RATE_BP) as f64 / 10_000.0,
            admin_rate: settings.admin_bp.unwrap_or(DEFAULT_ADMIN_BP) as f64 / 10_000.0,
            selling_rate: selling,
        };
        let report = estate_report::settle(&input);
        Ok(EstateView {
            report,
            year: pick,
            age: row.age,
            first_year: first.year,
            last_year: last.year,
            first_age: first.age,
            settings: EstateRow { heirs, ..settings },
            heirs_from_family: from_family,
            children: h
                .children
                .iter()
                .map(|c| ChildOption {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    relation: child_relation(c.relation()),
                })
                .collect(),
            has_home: real > Money::ZERO,
            couple: h.people.len() > 1,
            first_death: plan.survivor.as_ref().and_then(|sv| {
                let name = |i: usize| h.people.get(i).map(|p| p.name.trim().to_string());
                let survivor = (0..h.people.len()).find(|&i| i != sv.deceased)?;
                Some(FirstDeath {
                    who: name(sv.deceased)?,
                    year: sv.death_year,
                    survivor: name(survivor)?,
                })
            }),
        })
    }

    /// Save heirs and giving into the plan being viewed.
    pub fn save_estate(&self, row: &EstateRow) -> Result<(), String> {
        self.require_edit()?;
        validate(row)?;
        let mut h = self.viewed_household()?;
        h.estate = Some(row.clone());
        self.save_viewed_household(&h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::household::ChildRow;

    fn child(id: &str, name: &str) -> ChildRow {
        ChildRow {
            id: id.into(),
            name: name.into(),
            birth_year: 2015,
            ..Default::default()
        }
    }

    #[test]
    fn children_share_equally_until_heirs_are_named() {
        let mut h = Household::sample();
        h.children = vec![child("a", "Nora"), child("b", "Leo")];
        let (rows, fam) = heirs_of(&h);
        assert!(fam);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].share_bp, 5000);
        h.estate = Some(EstateRow {
            heirs: vec![
                HeirRow {
                    child_id: Some("a".into()),
                    name: "old name".into(),
                    share_bp: 7000,
                    relation: "child".into(),
                },
                HeirRow {
                    child_id: Some("gone".into()),
                    name: "Removed".into(),
                    share_bp: 1000,
                    relation: "child".into(),
                },
                HeirRow {
                    child_id: None,
                    name: "Aunt May".into(),
                    share_bp: 3000,
                    relation: "other".into(),
                },
            ],
            ..Default::default()
        });
        let (rows, fam) = heirs_of(&h);
        assert!(!fam);
        let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Nora", "Aunt May"]);
    }

    #[test]
    fn bad_settings_are_refused() {
        let ok = EstateRow::default();
        assert!(validate(&ok).is_ok());
        let mut r = ok.clone();
        r.charity_bp = 12_000;
        assert!(validate(&r).is_err());
        let mut r = ok.clone();
        r.heirs.push(HeirRow {
            child_id: None,
            name: " ".into(),
            share_bp: 100,
            relation: "child".into(),
        });
        assert!(validate(&r).is_err());
        let mut r = ok;
        r.heirs.push(HeirRow {
            child_id: None,
            name: "Sam".into(),
            share_bp: 100,
            relation: "cousin".into(),
        });
        assert!(validate(&r).is_err());
    }
}
