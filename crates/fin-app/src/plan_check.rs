//! "Is my plan complete?": what the retirement plan is missing or may have wrong, each with
//! where to fix it. Judged from what is stored (the household, the books and the vault), on
//! this computer, with no model needed; Ask and the assistant tools give the same answer.
use crate::App;
use chrono::Datelike;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanGap {
    pub key: String,
    /// What's missing, in a few words.
    pub title: String,
    /// Why it matters or what was seen, in a sentence.
    pub detail: String,
    /// The sidebar page that fixes it.
    pub page: String,
    /// The field on that page, by its label, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// "high" for gaps that change the answer a lot, else "normal".
    pub weight: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanCheck {
    pub complete: bool,
    /// Biggest gaps first.
    pub gaps: Vec<PlanGap>,
    /// What looks complete, in a few words each.
    pub looks_good: Vec<String>,
    /// The answer in a sentence or two.
    pub summary: String,
}

/// Plan figures this far off what the books show are worth a look.
const OFF_BY: f64 = 0.25;

fn gap(
    key: &str,
    title: &str,
    detail: String,
    page: &str,
    field: Option<&str>,
    high: bool,
) -> PlanGap {
    PlanGap {
        key: key.into(),
        title: title.into(),
        detail,
        page: page.into(),
        field: field.map(String::from),
        weight: if high { "high" } else { "normal" }.into(),
    }
}

fn dollars(cents: i64) -> String {
    fin_core::Money::from_cents((cents + 50) / 100 * 100)
        .to_string()
        .trim_end_matches(".00")
        .to_string()
}

impl App {
    pub fn plan_check(&self) -> Result<PlanCheck, String> {
        let today = (self.clock)();
        let h = self.household()?;
        let saved = self.household_is_saved()?;
        let mut gaps = vec![];
        let mut good = vec![];

        if !saved {
            gaps.push(gap(
                "household",
                "Your household",
                "The plan still uses example figures. Enter who's in your household, your income, savings and spending.".into(),
                "Retirement",
                Some("People"),
                true,
            ));
        } else {
            good.push("Your household is saved".into());
        }

        let age = h.age_on(today).unwrap_or(0);
        let working: Vec<_> = h.people.iter().filter(|p| p.retire_age > age).collect();
        let earned = h.streams.iter().any(|s| {
            s.annual_cents > 0
                && s.kind
                    .as_deref()
                    .is_none_or(|k| k.is_empty() || k == "wages")
        });
        if saved && !working.is_empty() && !earned {
            gaps.push(gap(
                "income",
                "Your pay",
                "Someone in the plan hasn't retired yet, but there's no pay coming in. A paystub on the Import page fills it in.".into(),
                "Retirement",
                Some("Income"),
                true,
            ));
        } else if earned {
            good.push("Income".into());
        }

        let birth_year = |b: &str| b.get(..4).and_then(|y| y.parse::<i32>().ok());
        let no_ss: Vec<String> = h
            .people
            .iter()
            .filter(|p| {
                p.ss_annual_cents == 0
                    && birth_year(&p.birth_date).is_some_and(|y| today.year() - y < 70)
            })
            .map(|p| {
                if p.name.trim().is_empty() {
                    "you".to_string()
                } else {
                    p.name.trim().to_string()
                }
            })
            .collect();
        if !no_ss.is_empty() {
            gaps.push(gap(
                "social_security",
                "Social Security",
                format!(
                    "No Social Security for {}. Your SSA statement (ssa.gov) on the Import page gives the real figure.",
                    no_ss.join(" and ")
                ),
                "Import",
                None,
                true,
            ));
        } else {
            good.push("Social Security".into());
        }

        let saved_cents = h.cash_cents + h.taxable_cents + h.traditional_cents + h.roth_cents;
        if saved && saved_cents == 0 {
            gaps.push(gap(
                "savings",
                "What you've saved",
                "The plan has no savings or investments in it.".into(),
                "Retirement",
                Some("Cash"),
                true,
            ));
        }
        let sheet = self.balance_sheet()?;
        let books_assets: i64 = sheet
            .assets
            .iter()
            // Hand-entered homes, cars and the like aren't savings the plan draws on.
            .filter(|l| !matches!(l.kind.as_str(), "property" | "other"))
            .map(|l| l.cents)
            .sum();
        if saved && books_assets > 0 && saved_cents > 0 {
            let off = (saved_cents - books_assets).abs() as f64 / books_assets.max(1) as f64;
            if off > OFF_BY {
                gaps.push(gap(
                    "savings_match",
                    "Savings differ from your accounts",
                    format!(
                        "The plan counts {} saved; your accounts in Golden hold {}.",
                        dollars(saved_cents),
                        dollars(books_assets)
                    ),
                    "Retirement",
                    Some("Cash"),
                    false,
                ));
            } else {
                good.push("Savings match your accounts".into());
            }
        }

        let books = self.plan_from_books()?;
        if let (true, Some(spent)) = (saved, books.spending_cents) {
            if books.months_with_data >= 3 && spent > 0 {
                let off = (h.spending_cents - spent).abs() as f64 / spent as f64;
                if off > OFF_BY {
                    gaps.push(gap(
                        "spending_match",
                        "Spending differs from your books",
                        format!(
                            "The plan spends {} a year; your last {} months of statements come to {} a year.",
                            dollars(h.spending_cents),
                            books.months_with_data,
                            dollars(spent)
                        ),
                        "Retirement",
                        Some("Spending per year"),
                        true,
                    ));
                } else {
                    good.push("Spending matches your books".into());
                }
            }
        }

        if !h.health {
            gaps.push(gap(
                "health",
                "Healthcare costs",
                "Premiums before 65, out-of-pocket costs and long-term care aren't in the plan."
                    .into(),
                "Retirement",
                Some("Include healthcare estimates"),
                false,
            ));
        } else {
            good.push("Healthcare costs".into());
        }

        let paid_mortgage = sheet.debts.iter().any(|l| {
            l.kind.to_ascii_lowercase().contains("mortgage")
                || l.name.to_ascii_lowercase().contains("mortgage")
        }) || self.spent_on("mortgage")?;
        if h.home.is_none() && paid_mortgage {
            gaps.push(gap(
                "home",
                "Your home",
                "Your books show a mortgage, but the plan has no home: its value, the loan and when it's paid off.".into(),
                "Retirement",
                Some("Home value"),
                false,
            ));
        }

        let refine = self.refine_plan()?;
        if saved && refine.to_review > 0 {
            gaps.push(gap(
                "assumed",
                "Values Golden assumed",
                format!(
                    "{} {} filled in for you, such as the investment return. Keep or change each one.",
                    refine.to_review,
                    if refine.to_review == 1 { "value was" } else { "values were" }
                ),
                "Retirement",
                Some("Refine your plan"),
                false,
            ));
        }

        gaps.sort_by_key(|g| g.weight != "high");
        let summary = match gaps.len() {
            0 => "Your plan looks complete: everything Golden checks is filled in and matches your books.".to_string(),
            n => {
                let first: Vec<&str> = gaps.iter().take(3).map(|g| g.title.as_str()).collect();
                format!(
                    "Not yet: {} {} to look at. Start with {}.",
                    n,
                    if n == 1 { "thing" } else { "things" },
                    first.join(", ").to_lowercase()
                )
            }
        };
        Ok(PlanCheck {
            complete: gaps.is_empty(),
            gaps,
            looks_good: good,
            summary,
        })
    }

    /// Whether any spending in the last year is filed under `category` (case ignored).
    fn spent_on(&self, category: &str) -> Result<bool, String> {
        let today = (self.clock)();
        let from = today - chrono::Duration::days(365);
        Ok(self
            .db
            .txns_between(from, today)
            .map_err(|e| e.to_string())?
            .iter()
            .any(|t| {
                t.amount.cents() < 0
                    && t.category
                        .as_deref()
                        .is_some_and(|c| c.eq_ignore_ascii_case(category))
            }))
    }
}
