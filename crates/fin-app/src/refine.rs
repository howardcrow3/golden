//! "Refine your plan": every value Golden assumed on the person's behalf, in one list, each
//! with Keep or Change. A value counts as assumed until the person picks it, changes it, or
//! keeps it; keeping remembers the value kept, so if the default behind it later changes the
//! item comes back for another look.
use crate::household::Household;
use crate::App;
use serde::Serialize;
use std::collections::BTreeMap;

const KEPT_KEY: &str = "refine.kept";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RefineItem {
    /// Stable id: "assumption:real_return", "spending_rule", "ss:<person id>", …
    pub key: String,
    /// "market", "retirement", "spending", "health" or "income".
    pub area: String,
    pub label: String,
    /// The value in use, in words.
    pub value: String,
    /// Why it matters, in one sentence.
    pub why: String,
    /// "assumed" (needs a look), "kept" (looked at and kept) or "yours" (set by the person).
    pub status: String,
    /// For assumptions with options: the key to pass to `set_pick`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Refine {
    /// The plan still shows the example household.
    pub example: bool,
    pub items: Vec<RefineItem>,
    /// Items still marked "assumed".
    pub to_review: usize,
}

fn assumption_name(key: &str) -> (&'static str, &'static str, &'static str) {
    match key {
        "real_return" => (
            "Investment return after inflation",
            "market",
            "The biggest single driver of how long the money lasts.",
        ),
        "return_volatility" => (
            "How much markets swing",
            "market",
            "Bigger swings early in retirement can cut the chance of success.",
        ),
        "horizon_age" => (
            "Plan until age",
            "retirement",
            "Planning for a longer life needs more savings but guards against running out.",
        ),
        "ss_claim_age" => (
            "Claim Social Security at",
            "income",
            "Claiming later pays more each month for the rest of your life.",
        ),
        "spending_change" => (
            "Spending in retirement",
            "spending",
            "Many retirees spend a little less each year; healthcare can push the other way.",
        ),
        _ => ("", "market", ""),
    }
}

fn dollars(cents: i64) -> String {
    let d = (cents.abs() + 50) / 100;
    let s = d.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("${out}")
}

fn spending_rule_text(r: &str) -> &'static str {
    match r {
        "percent" => "A fixed percent of what's invested each year",
        "vpw" => "Variable withdrawals by age",
        "guardrails" => "Guardrails: cut or raise spending when markets move a lot",
        _ => "The same amount every year, whatever markets do",
    }
}

fn withdrawal_order_text(r: &str) -> &'static str {
    match r {
        "traditional_first" => "Pre-tax accounts first",
        "roth_first" => "Roth first",
        "blended" => "A blend of accounts each year",
        _ => "Cash and taxable first, then pre-tax, then Roth",
    }
}

impl App {
    fn kept(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(self
            .db
            .get_setting(KEPT_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// Every value the plan assumed, with what's been looked at. Assumed items come first.
    pub fn refine_plan(&self) -> Result<Refine, String> {
        let example = !self.household_is_saved()?;
        let h: Household = self.viewed_household()?;
        let kept = self.kept()?;
        let mut items = vec![];
        let mut push = |key: String,
                        area: &str,
                        label: String,
                        value: String,
                        why: &str,
                        by_person: bool,
                        pick_key: Option<String>| {
            let status = if by_person {
                "yours"
            } else if kept.get(&key) == Some(&value) {
                "kept"
            } else {
                "assumed"
            };
            items.push(RefineItem {
                key,
                area: area.into(),
                label,
                value,
                why: why.into(),
                status: status.into(),
                pick_key,
            });
        };

        for a in self.assumptions()? {
            let (name, area, why) = assumption_name(&a.key);
            let name = if name.is_empty() {
                a.key.replace('_', " ")
            } else {
                name.to_string()
            };
            let value = a
                .options
                .iter()
                .find(|o| o.label == a.active)
                .map(|o| {
                    if o.source.is_empty() {
                        o.label.clone()
                    } else {
                        format!("{} ({})", o.label, o.source)
                    }
                })
                .unwrap_or_else(|| a.active.clone());
            push(
                format!("assumption:{}", a.key),
                area,
                name,
                value,
                why,
                a.picked,
                Some(a.key.clone()),
            );
        }
        push(
            "spending_rule".into(),
            "spending",
            "How spending follows markets".into(),
            spending_rule_text(&h.spending_rule).into(),
            "Spending that bends with markets can make savings last much longer.",
            h.spending_rule != "fixed",
            None,
        );
        if h.spending_rule == "guardrails" || h.spending_rule == "percent" {
            push(
                "needs".into(),
                "spending",
                "Spending is never cut below".into(),
                match h.needs_cents {
                    Some(c) => format!("{} a year (your needs)", dollars(c)),
                    None if h.spending_rule == "percent" => {
                        format!(
                            "{} a year (a quarter of spending)",
                            dollars(h.spending_cents / 4)
                        )
                    }
                    None => "No floor".into(),
                },
                "Set your needs so a bad year only trims wants, not rent and groceries.",
                h.needs_cents.is_some(),
                None,
            );
        }
        push(
            "leftover".into(),
            "retirement",
            "Money left over each year".into(),
            "Invested in a taxable account".into(),
            "Pay that isn't spent or put in a retirement account keeps growing for you.",
            false,
            None,
        );
        push(
            "withdrawal_order".into(),
            "retirement",
            "Which accounts to spend from first".into(),
            withdrawal_order_text(&h.withdrawal_order).into(),
            "The order changes how much tax you pay over retirement.",
            h.withdrawal_order != "standard",
            None,
        );
        push(
            "health".into(),
            "health",
            "Healthcare costs".into(),
            if h.health {
                "Premiums before 65, out-of-pocket costs and a long-term care spell".into()
            } else {
                "Not included (only Medicare premiums from 65)".into()
            },
            "Healthcare is one of the largest costs in retirement for most people.",
            h.health,
            None,
        );
        if h.health {
            let ltc_cents = h
                .health_detail
                .as_ref()
                .map_or(11_000_000, |d| d.ltc_annual_cents);
            let state = h.state.to_ascii_uppercase();
            let median =
                fin_plan::carecost::cost(&state, fin_plan::carecost::Care::NursingHomeSemiPrivate);
            let near = (ltc_cents - median.annual.cents()).abs() <= 100_000;
            let place = if median.national_fallback {
                "the national median".to_string()
            } else {
                format!("the {state} median")
            };
            push(
                "ltc_cost".into(),
                "health",
                "Long-term care cost".into(),
                if near {
                    format!("{} a year ({place}, semi-private nursing home)", dollars(ltc_cents))
                } else {
                    format!(
                        "{} a year ({place} is {})",
                        dollars(ltc_cents),
                        dollars(median.annual.cents())
                    )
                },
                "Care costs differ a lot by state; pick a type of care under Healthcare to use your state's figure.",
                false,
                None,
            );
        }
        push(
            "medicare".into(),
            "health",
            "Medicare premiums from 65".into(),
            if h.medicare {
                "Included, with the higher-income surcharge (IRMAA)".into()
            } else {
                "Left out".into()
            },
            "Premiums rise with income, so big withdrawals can cost more than tax.",
            !h.medicare,
            None,
        );
        for p in &h.people {
            let who = if p.name.trim().is_empty() {
                "You".to_string()
            } else {
                p.name.trim().to_string()
            };
            push(
                format!("ss:{}", p.id),
                "income",
                format!("{who}'s Social Security"),
                format!("{} a year in today's dollars", dollars(p.ss_annual_cents)),
                "Read your SSA statement on the Documents page to use your real figure.",
                !example,
                None,
            );
            push(
                format!("retire:{}", p.id),
                "retirement",
                format!("{who} retires at"),
                format!("Age {}", p.retire_age),
                "A year or two either way changes the plan more than almost anything else.",
                !example,
                None,
            );
        }
        // Assumed first, then kept, then the person's own; the list order within each.
        let rank = |s: &str| match s {
            "assumed" => 0,
            "kept" => 1,
            _ => 2,
        };
        items.sort_by_key(|i| rank(&i.status));
        let to_review = items.iter().filter(|i| i.status == "assumed").count();
        Ok(Refine {
            example,
            items,
            to_review,
        })
    }

    /// Keep an assumed value as it is. Returns the list again.
    pub fn keep_assumption(&self, key: &str) -> Result<Refine, String> {
        self.require_edit()?;
        let now = self.refine_plan()?;
        let item = now
            .items
            .iter()
            .find(|i| i.key == key)
            .ok_or("That value is no longer in the plan.")?;
        let mut kept = self.kept()?;
        kept.insert(item.key.clone(), item.value.clone());
        let json = serde_json::to_string(&kept).map_err(|e| e.to_string())?;
        self.db
            .set_setting(KEPT_KEY, &json)
            .map_err(|e| e.to_string())?;
        self.refine_plan()
    }

    /// Keep every assumed value at once.
    pub fn keep_all_assumptions(&self) -> Result<Refine, String> {
        self.require_edit()?;
        let now = self.refine_plan()?;
        let mut kept = self.kept()?;
        for i in now.items.iter().filter(|i| i.status == "assumed") {
            kept.insert(i.key.clone(), i.value.clone());
        }
        let json = serde_json::to_string(&kept).map_err(|e| e.to_string())?;
        self.db
            .set_setting(KEPT_KEY, &json)
            .map_err(|e| e.to_string())?;
        self.refine_plan()
    }
}

#[cfg(test)]
mod tests {
    use super::dollars;

    #[test]
    fn dollars_have_commas() {
        assert_eq!(dollars(3_800_000), "$38,000");
        assert_eq!(dollars(99), "$1");
        assert_eq!(dollars(123_456_789), "$1,234,568");
    }
}
