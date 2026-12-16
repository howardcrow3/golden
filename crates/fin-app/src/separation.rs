//! A separation or divorce in the plan: the saved settings, the costs and support payments it
//! brings, and a side-by-side of the two households afterward. Engine rules are in
//! `fin_plan::separation`.
use crate::household::{ChildRow, Household};
use crate::App;
use chrono::Datelike;
use fin_core::Money;
use fin_plan::projection::OneTimeCost;
use fin_plan::separation::{Separation, DEFAULT_KEEP, DEFAULT_SPENDING_SHARE};
use serde::{Deserialize, Serialize};

/// A separation from a partner. Everything but `person` and `year` may be left out, which
/// means the default assumption.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparationRow {
    /// Count the separation in this plan. Off, the settings are kept but the plan ignores
    /// them; usually it is on in an alternate plan and off (or absent) in the Base plan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on: bool,
    /// Index into `people` of the partner who leaves (1 or more).
    #[serde(default = "default_partner")]
    pub person: usize,
    pub year: i32,
    /// Your share of the accounts, basis points; missing means half.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_bp: Option<i32>,
    /// Your spending afterward as a share of the couple's, basis points; missing means 71%.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spending_bp: Option<i32>,
    /// One-off legal, mediation and moving costs in the separation year.
    #[serde(default)]
    pub costs_cents: i64,
    /// Alimony per year: positive if you pay it, negative if you receive it.
    #[serde(default)]
    pub alimony_cents: i64,
    /// Last year of alimony; missing means for as many years as half the marriage, or 5 when
    /// that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alimony_until: Option<i32>,
    /// Child support per year: positive if you pay it, negative if you receive it. It ends the
    /// year the youngest child turns 18.
    #[serde(default)]
    pub child_support_cents: i64,
    /// The children live with you (head of household while they are at home).
    #[serde(default = "yes")]
    pub children_with_you: bool,
}

fn default_partner() -> usize {
    1
}
fn yes() -> bool {
    true
}

/// How many years alimony runs when no end year is given.
pub const DEFAULT_ALIMONY_YEARS: i32 = 5;

/// The last year a child (not a grandchild or other dependent) is under 18, if any.
pub fn youngest_until(children: &[ChildRow]) -> Option<i32> {
    children
        .iter()
        .filter(|c| c.relation() == "child")
        .map(|c| c.year_born() + 17)
        .max()
}

impl SeparationRow {
    pub fn keep(&self) -> f64 {
        self.keep_bp.map_or(DEFAULT_KEEP, |b| b as f64 / 10_000.0)
    }
    pub fn spending_share(&self) -> f64 {
        self.spending_bp
            .map_or(DEFAULT_SPENDING_SHARE, |b| b as f64 / 10_000.0)
    }
    pub fn alimony_last_year(&self) -> i32 {
        self.alimony_until
            .unwrap_or(self.year + DEFAULT_ALIMONY_YEARS - 1)
    }

    pub(crate) fn check(&self, people: usize, this_year: i32) -> Result<(), String> {
        if people < 2 {
            return Err("A separation needs two adults in the household.".into());
        }
        if self.person == 0 || self.person >= people {
            return Err("Choose the partner you separate from.".into());
        }
        if self.year < this_year - 1 || self.year > this_year + 60 {
            return Err(format!(
                "Separation: pick a year from {this_year} on, like {}.",
                this_year + 1
            ));
        }
        if self.keep_bp.is_some_and(|b| !(0..=10_000).contains(&b)) {
            return Err("Your share of the accounts should be from 0% to 100%.".into());
        }
        if self
            .spending_bp
            .is_some_and(|b| !(10..=15_000).contains(&b))
        {
            return Err("Spending afterward should be from 0% to 150% of today's.".into());
        }
        if self.costs_cents < 0 {
            return Err("Separation costs cannot be negative.".into());
        }
        if self
            .alimony_until
            .is_some_and(|y| y < self.year || y > self.year + 60)
        {
            return Err("Alimony should end in or after the separation year.".into());
        }
        Ok(())
    }

    pub fn to_engine(&self, children: &[ChildRow]) -> Separation {
        Separation {
            partner: self.person,
            year: self.year,
            keep: self.keep(),
            spending_share: self.spending_share(),
            dependent_until: if self.children_with_you {
                youngest_until(children).filter(|y| *y >= self.year)
            } else {
                None
            },
        }
    }

    /// One-off costs, alimony and child support as yearly cash in or out (none of it taxed:
    /// alimony under divorces after 2018 is neither deductible nor income).
    pub fn flows(&self, children: &[ChildRow]) -> Vec<OneTimeCost> {
        let mut out = vec![];
        if self.costs_cents > 0 {
            out.push(OneTimeCost {
                year: self.year,
                amount: Money::from_cents(self.costs_cents),
            });
        }
        if self.alimony_cents != 0 {
            for y in self.year..=self.alimony_last_year() {
                out.push(OneTimeCost {
                    year: y,
                    amount: Money::from_cents(self.alimony_cents),
                });
            }
        }
        if self.child_support_cents != 0 {
            if let Some(last) = youngest_until(children) {
                for y in self.year..=last {
                    out.push(OneTimeCost {
                        year: y,
                        amount: Money::from_cents(self.child_support_cents),
                    });
                }
            }
        }
        out
    }
}

/// The two households after a separation, in today's dollars.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeparationOutlook {
    pub year: i32,
    pub partner: String,
    /// Accounts each side starts with (cash, investments, retirement).
    pub yours_cents: i64,
    pub theirs_cents: i64,
    /// Yearly pay each side keeps in the separation year.
    pub your_income_cents: i64,
    pub their_income_cents: i64,
    /// Everyday spending each household needs afterward (the same share of the couple's).
    pub your_spending_cents: i64,
    pub their_spending_cents: i64,
    /// Support you pay each year (negative when you receive it), for the first year.
    pub support_cents: i64,
    pub filing_after: String,
    /// Whether the plan being viewed counts the separation.
    pub on: bool,
}

/// The two-household picture for a separation setting on `h`.
pub fn outlook(h: &Household, row: &SeparationRow) -> SeparationOutlook {
    let total = h.cash_cents + h.taxable_cents + h.traditional_cents + h.roth_cents;
    let yours = (total as f64 * row.keep()).round() as i64;
    let pay = |who: usize| -> i64 {
        h.streams
            .iter()
            .filter(|s| s.person == who)
            .filter(|s| s.start_year.is_none_or(|a| a <= row.year))
            .filter(|s| s.end_year.is_none_or(|b| b >= row.year))
            .map(|s| s.annual_cents)
            .sum()
    };
    let spend = (h.spending_cents as f64 * row.spending_share()).round() as i64;
    let child_years = youngest_until(&h.children).is_some_and(|y| y >= row.year);
    let support = row.alimony_cents
        + if child_years {
            row.child_support_cents
        } else {
            0
        };
    let filing = row
        .to_engine(&h.children)
        .filing(fin_plan::tax::FilingStatus::MarriedJoint, row.year);
    SeparationOutlook {
        year: row.year,
        partner: h
            .people
            .get(row.person)
            .map(|p| p.name.clone())
            .unwrap_or_default(),
        yours_cents: yours,
        theirs_cents: total - yours,
        your_income_cents: (0..h.people.len())
            .filter(|k| *k != row.person)
            .map(pay)
            .sum(),
        their_income_cents: pay(row.person),
        your_spending_cents: spend,
        their_spending_cents: spend,
        support_cents: support,
        filing_after: match filing {
            fin_plan::tax::FilingStatus::HeadOfHousehold => "head_of_household",
            _ => "single",
        }
        .into(),
        on: row.on,
    }
}

/// The separation card: the settings (saved, or the defaults) and the two households.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SeparationView {
    pub row: SeparationRow,
    pub outlook: SeparationOutlook,
    /// Whether the settings are Golden's defaults (nothing saved yet).
    pub assumed: bool,
}

impl App {
    /// The separation card for the plan being viewed.
    pub fn separation_view(&self) -> Result<Option<SeparationView>, String> {
        let assumed = self.viewed_household()?.separation.is_none();
        Ok(self
            .separation_outlook()?
            .map(|(row, outlook)| SeparationView {
                row,
                outlook,
                assumed,
            }))
    }

    /// The separation settings of the plan being viewed, or a default one (partner 2, two years
    /// from now, every assumption at its default) when none is saved.
    pub fn separation_outlook(&self) -> Result<Option<(SeparationRow, SeparationOutlook)>, String> {
        let h = self.viewed_household()?;
        if h.people.len() < 2 {
            return Ok(None);
        }
        let row = h.separation.clone().unwrap_or(SeparationRow {
            person: 1,
            year: (self.clock)().year() + 2,
            children_with_you: true,
            ..Default::default()
        });
        let o = outlook(&h, &row);
        Ok(Some((row, o)))
    }

    /// Save separation settings into the plan being viewed.
    pub fn save_separation(&self, row: Option<SeparationRow>) -> Result<(), String> {
        let mut h = self.viewed_household()?;
        h.separation = row;
        self.save_viewed_household(&h)
    }

    /// Make an alternate plan that includes the separation, so it can be compared with the plan
    /// as it is. Returns the new plan's id.
    pub fn plan_separation(&self, row: SeparationRow) -> Result<u32, String> {
        let base = self.household_for(None)?;
        let mut h = base.clone();
        let row = SeparationRow { on: true, ..row };
        row.check(h.people.len(), (self.clock)().year())?;
        h.separation = Some(row.clone());
        let name = format!(
            "Separation in {}{}",
            row.year,
            h.people
                .get(row.person)
                .map(|p| format!(" from {}", p.name.trim()))
                .filter(|s| s.len() > 6)
                .unwrap_or_default()
        );
        let taken: Vec<String> = self
            .list_scenarios()?
            .into_iter()
            .map(|s| s.name.to_lowercase())
            .collect();
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    name.clone()
                } else {
                    format!("{name} ({n})")
                }
            })
            .find(|n| !taken.contains(&n.to_lowercase()))
            .unwrap_or(name);
        let plan = self.new_plan(&name)?;
        self.save_household_in(Some(plan.id), &h)?;
        Ok(plan.id)
    }
}
