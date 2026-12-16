//! Stock option grants in Stock pay (INV-04): ISO and NSO grants with their strike and vesting,
//! the AMT room for holding incentive options, and future vests added to the plan as one-time
//! income. The arithmetic lives in `fin_plan::options`.
use crate::App;
use chrono::Datelike;
use fin_plan::options::{
    amt_cents, amt_free_spread_cents, by_year, spread_cents, vested_by, vests, OptionGrant,
    OptionKind,
};
use fin_plan::tax::FilingStatus;
use serde::{Deserialize, Serialize};

const KEY: &str = "option_grants";
const MAX_GRANTS: usize = 30;
/// Plan income added from grants carries this label, so adding again replaces it.
pub const PLAN_LABEL: &str = "Stock options: ";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredGrant {
    #[serde(flatten)]
    pub grant: OptionGrant,
    /// What a share is worth now (the 409A value for a private company).
    pub price_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearVest {
    pub year: i32,
    pub shares: i64,
    pub spread_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantSummary {
    pub index: usize,
    pub name: String,
    pub kind: OptionKind,
    pub vested: i64,
    pub unvested: i64,
    /// Vested and not yet exercised.
    pub exercisable: i64,
    /// The spread on the exercisable shares at today's price.
    pub exercisable_spread_cents: i64,
    pub next_vest: Option<String>,
    pub next_vest_shares: i64,
    /// Vests from this year on (this year counts only vests still to come).
    pub years: Vec<YearVest>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AmtHint {
    pub wages_cents: i64,
    pub filing: String,
    /// ISO spread you could exercise and hold this year with no AMT.
    pub free_spread_cents: i64,
    /// The spread on every exercisable ISO share, and the AMT if all were exercised and held.
    pub iso_spread_cents: i64,
    pub amt_if_all_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionsSummary {
    pub grants: Vec<GrantSummary>,
    pub amt: Option<AmtHint>,
}

impl App {
    pub fn option_grants(&self) -> Result<Vec<StoredGrant>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) if !s.is_empty() => {
                serde_json::from_str(&s).map_err(|e| format!("option grants are unreadable: {e}"))
            }
            _ => Ok(vec![]),
        }
    }

    fn store_grants(&self, g: &[StoredGrant]) -> Result<(), String> {
        self.db
            .set_setting(KEY, &serde_json::to_string(g).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }

    /// Add a grant, or replace the one at `index`.
    pub fn save_option_grant(
        &self,
        index: Option<usize>,
        g: StoredGrant,
    ) -> Result<OptionsSummary, String> {
        self.require_edit()?;
        g.grant.validate()?;
        if g.price_cents < 0 || g.price_cents > 100_000_000 {
            return Err("Enter what a share is worth now.".into());
        }
        let mut all = self.option_grants()?;
        match index {
            Some(i) if i < all.len() => all[i] = g,
            Some(_) => return Err("That grant is gone.".into()),
            None if all.len() >= MAX_GRANTS => {
                return Err(format!("You can keep up to {MAX_GRANTS} grants."))
            }
            None => all.push(g),
        }
        self.store_grants(&all)?;
        self.options_summary()
    }

    pub fn delete_option_grant(&self, index: usize) -> Result<OptionsSummary, String> {
        self.require_edit()?;
        let mut all = self.option_grants()?;
        if index >= all.len() {
            return Err("That grant is gone.".into());
        }
        all.remove(index);
        self.store_grants(&all)?;
        self.options_summary()
    }

    /// Wages this year from the household's job income, and its filing status.
    fn wages_and_filing(&self) -> Result<(i64, FilingStatus, String), String> {
        let h = self.household()?;
        let year = (self.clock)().year();
        let wages: i64 = h
            .streams
            .iter()
            .filter(|s| matches!(s.kind.as_deref(), None | Some("") | Some("wages")))
            .filter(|s| !s.label.starts_with(PLAN_LABEL))
            .filter(|s| {
                s.start_year.is_none_or(|y| y <= year) && s.end_year.is_none_or(|y| y >= year)
            })
            .map(|s| s.annual_cents)
            .sum();
        let fs: FilingStatus = serde_json::from_value(serde_json::Value::String(h.filing.clone()))
            .unwrap_or(FilingStatus::Single);
        Ok((wages, fs, h.filing))
    }

    pub fn options_summary(&self) -> Result<OptionsSummary, String> {
        let today = (self.clock)();
        let mut grants = vec![];
        let mut iso_spread = 0i64;
        for (index, s) in self.option_grants()?.into_iter().enumerate() {
            let g = &s.grant;
            let vested = vested_by(g, today)?;
            let exercisable = (vested - g.exercised).max(0);
            let next = vests(g)?.into_iter().find(|(d, _)| *d > today);
            let years = by_year(g, today.year())?
                .into_iter()
                .map(|(year, shares)| {
                    // This year: only what is still to vest.
                    let shares = if year == today.year() {
                        vests(g)
                            .unwrap_or_default()
                            .iter()
                            .filter(|(d, _)| d.year() == year && *d > today)
                            .map(|(_, n)| n)
                            .sum()
                    } else {
                        shares
                    };
                    YearVest {
                        year,
                        shares,
                        spread_cents: spread_cents(g, shares, s.price_cents),
                    }
                })
                .filter(|y| y.shares > 0)
                .collect();
            let exercisable_spread = spread_cents(g, exercisable, s.price_cents);
            if g.kind == OptionKind::Iso {
                iso_spread += exercisable_spread;
            }
            grants.push(GrantSummary {
                index,
                name: g.name.clone(),
                kind: g.kind,
                vested,
                unvested: g.shares - vested,
                exercisable,
                exercisable_spread_cents: exercisable_spread,
                next_vest: next.map(|(d, _)| d.to_string()),
                next_vest_shares: next.map(|(_, n)| n).unwrap_or(0),
                years,
            });
        }
        let amt = if grants.iter().any(|g| g.kind == OptionKind::Iso) {
            let (wages, fs, filing) = self.wages_and_filing()?;
            Some(AmtHint {
                wages_cents: wages,
                filing,
                free_spread_cents: amt_free_spread_cents(fs, wages),
                iso_spread_cents: iso_spread,
                amt_if_all_cents: amt_cents(fs, wages, iso_spread),
            })
        } else {
            None
        };
        Ok(OptionsSummary { grants, amt })
    }

    /// Put future vests in the plan as one-time income in their years, assuming options are
    /// exercised and sold as they vest: NSO spread is wages (with payroll tax), ISO spread sold
    /// the same year is ordinary income without payroll tax. Replaces what was added before.
    /// Returns how many years of income were added.
    pub fn add_options_to_plan(&self) -> Result<usize, String> {
        self.require_edit()?;
        let summary = self.options_summary()?;
        let mut h = self.household()?;
        h.streams.retain(|s| !s.label.starts_with(PLAN_LABEL));
        let mut added = 0;
        for g in &summary.grants {
            for y in &g.years {
                if y.spread_cents <= 0 {
                    continue;
                }
                h.streams.push(crate::household::StreamRow {
                    id: String::new(),
                    label: format!("{PLAN_LABEL}{} {}", g.name, y.year),
                    person: 0,
                    annual_cents: y.spread_cents,
                    self_employed: false,
                    start_year: Some(y.year),
                    end_year: Some(y.year),
                    contribution_cents: 0,
                    kind: match g.kind {
                        OptionKind::Nso => None,
                        OptionKind::Iso => Some("other".into()),
                    },
                    employer_match_cents: 0,
                    hsa_cents: 0,
                    ..Default::default()
                });
                added += 1;
            }
        }
        self.save_household(&h)?;
        Ok(added)
    }
}
