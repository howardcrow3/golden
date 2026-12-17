//! The plan in one sentence, for the top of Overview: "You can retire at 63 and spend $6,200 a
//! month with an 85% chance the money lasts to 95." Built from the saved household and a plan
//! run, in plain words, with no advice in it.
use crate::household::Household;
use crate::App;
use chrono::{Datelike, NaiveDate};
use fin_plan::quickplan::{self, QuickPlanResult};
use serde::Serialize;

/// Runs for the Overview summary: enough for a steady percentage, quick to compute.
pub const SUMMARY_RUNS: usize = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub sentence: String,
    /// "good", "ok" or "bad", as the verdict on the Retirement page.
    pub tone: String,
    pub success_rate: f64,
    pub horizon_age: i32,
    /// Planned spending per month in today's dollars.
    pub monthly_spending_cents: i64,
    /// The first person's retirement age, if they haven't retired yet.
    pub retire_age: Option<i32>,
    /// The plan still shows the example household.
    pub example: bool,
}

fn money(cents: i64) -> String {
    let d = (cents.abs() + 50) / 100;
    // Round to the nearest $100 above $1,000 so the sentence reads cleanly.
    let d = if d >= 1_000 { (d + 50) / 100 * 100 } else { d };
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

fn tone(rate: f64) -> &'static str {
    if rate >= 0.85 {
        "good"
    } else if rate >= 0.65 {
        "ok"
    } else {
        "bad"
    }
}

fn first_name(h: &Household, i: usize) -> String {
    h.people
        .get(i)
        .map(|p| p.name.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "you".into())
}

/// One sentence (two at most) for `h` given its plan result `r`.
pub fn summarize(
    h: &Household,
    r: &QuickPlanResult,
    today: NaiveDate,
    example: bool,
) -> Result<PlanSummary, String> {
    let monthly = h.spending_cents / 12;
    let pct = (r.success_rate * 100.0).round() as i64;
    let age = h.age_on(today)?;
    let retire_age = h
        .people
        .first()
        .map(|p| p.retire_age)
        .filter(|ra| *ra > age);
    let spend = money(monthly);
    // "an 85% chance", "an 11% chance", "a 70% chance".
    let article = if pct == 8 || pct == 11 || pct == 18 || (80..=89).contains(&pct) {
        "an"
    } else {
        "a"
    };
    let lasts = format!(
        "{article} {pct}% chance the money lasts to {}",
        r.horizon_age
    );
    let mut sentence = match (retire_age, h.people.len()) {
        (Some(ra), n) if n >= 2 => {
            let other = &h.people[1];
            format!(
                "If {} retires at {ra} and {} at {}, you can spend {spend} a month (in today's dollars) with {lasts}.",
                first_name(h, 0),
                first_name(h, 1),
                other.retire_age
            )
        }
        (Some(ra), _) => format!(
            "You can retire at {ra} and spend {spend} a month (in today's dollars) with {lasts}."
        ),
        (None, _) => {
            format!("Spending {spend} a month (in today's dollars) gives {lasts}.")
        }
    };
    if let Some(y) = r.depleted_year {
        let at = r
            .years
            .iter()
            .find(|p| p.year == y)
            .map(|p| p.age)
            .unwrap_or(age + (y - today.year()));
        sentence.push_str(&format!(
            " On the average path it runs out around age {at}."
        ));
    }
    let no_money = !h.has_money();
    if no_money {
        // Nothing entered: a chance of success for a household with no money is not a plan.
        sentence = "Your plan isn't set up yet. Enter your ages, savings, income and spending on the Retirement page to see when you can retire.".into();
    } else if example {
        sentence = format!(
            "Example plan: {} Enter your own household on the Retirement page.",
            sentence
        );
    }
    let example = example || no_money;
    Ok(PlanSummary {
        sentence,
        tone: if example {
            "ok".into()
        } else {
            tone(r.success_rate).into()
        },
        success_rate: r.success_rate,
        horizon_age: r.horizon_age,
        monthly_spending_cents: monthly,
        retire_age,
        example,
    })
}

impl App {
    /// Run the saved plan and say it in one sentence.
    pub fn plan_summary(&self) -> Result<PlanSummary, String> {
        let today = (self.clock)();
        let h = self.viewed_household()?;
        let (plan, picks) = self.plan(today)?;
        let r = quickplan::run_plan(&plan, &picks, SUMMARY_RUNS)?;
        summarize(&h, &r, today, !self.household_is_saved()?)
    }
}

#[cfg(test)]
mod tests {
    use super::money;

    #[test]
    fn round_money_reads_cleanly() {
        assert_eq!(money(750_000), "$7,500");
        assert_eq!(money(616_667), "$6,200");
        assert_eq!(money(45_000), "$450");
    }
}
