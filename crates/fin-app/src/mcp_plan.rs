//! Third set of assistant (MCP) tools: the planning explorers (Roth conversions, Social Security
//! claiming ages, history replays), budgets, holdings, estimated payments and gain harvesting.
//! All only read; nothing is saved.
use crate::App;
use serde_json::{json, Value};

/// Most stock/bond mixes one comparison runs.
pub const MAX_MIXES: usize = 6;

pub(crate) fn list() -> Vec<Value> {
    let s = |props: Value, req: &[&str]| json!({"type":"object","properties":props,"required":req});
    let share =
        json!({"type":"number","minimum":0,"maximum":1,"description":"Share in stocks, 0 to 1"});
    vec![
        json!({"name":"roth_conversions","description":"Compare Roth conversion strategies for the saved household up to an age: taxes paid, IRMAA and what is left (cents).",
               "inputSchema":s(json!({"untilAge":{"type":"integer","minimum":50,"maximum":100}}),&["untilAge"])}),
        json!({"name":"social_security_ages","description":"Compare claiming Social Security at each age from 62 to 70 for the saved household.","inputSchema":s(json!({}),&[])}),
        json!({"name":"history_replay","description":"Replay the saved plan through every start year in US market history at a stock share: how many start years it survives and the worst ones.",
               "inputSchema":s(json!({"stockShare":share}),&["stockShare"])}),
        json!({"name":"compare_mixes","description":"The history replay for several stock shares side by side.",
               "inputSchema":s(json!({"stockShares":{"type":"array","items":share,"minItems":1,"maxItems":MAX_MIXES}}),&["stockShares"])}),
        json!({"name":"budgets","description":"Every monthly budget by category, the overall budget and rollover settings (cents). With the business side on, side picks personal or business budgets.",
               "inputSchema":s(json!({"side":{"type":"string","enum":["all","personal","business"]}}),&[])}),
        json!({"name":"plan_check","description":"Is the retirement plan complete? What it is missing or may have wrong (no Social Security, spending far from the books, healthcare left out, values Golden assumed), each with the page that fixes it.","inputSchema":s(json!({}),&[])}),
        json!({"name":"closed_months","description":"Months the person has checked and closed (YYYY-MM). Lines in a closed month can't change.","inputSchema":s(json!({}),&[])}),
        json!({"name":"month_close_check","description":"Before closing a month: lines with no category, possible duplicates, balance checks and the month's totals. Nothing is closed.",
               "inputSchema":s(json!({"month":{"type":"string","description":"YYYY-MM"}}),&["month"])}),
        json!({"name":"cancel_list","description":"Regular payments the person has marked to cancel, kept in view until they stop.","inputSchema":s(json!({}),&[])}),
        json!({"name":"watch_lists","description":"The person's watch lists: groups of categories or merchants they keep an eye on, with limits.","inputSchema":s(json!({}),&[])}),
        json!({"name":"holdings","description":"Investment holdings the person entered (ticker, value, cost, fees, account).","inputSchema":s(json!({}),&[])}),
        json!({"name":"estimated_payments","description":"Estimated tax payments recorded for a year, and the total paid (federal and state, cents).",
               "inputSchema":s(json!({"year":{"type":"integer","minimum":2000,"maximum":2100}}),&["year"])}),
        json!({"name":"gain_harvesting","description":"Room to realize long-term gains at the 0% federal rate, and the distance to the ACA premium-credit cliff, for a year's income (2026 rules, cents).",
               "inputSchema":s(json!({"filing":{"type":"string","enum":["single","married_joint","married_separate","head_of_household"]},
                                     "incomeCents":{"type":"integer","minimum":0},"gainsCents":{"type":"integer","minimum":0},
                                     "householdSize":{"type":"integer","minimum":1,"maximum":12}}),&["filing","incomeCents","householdSize"])}),
    ]
}

fn ser<T: serde::Serialize>(x: T) -> Result<Value, String> {
    serde_json::to_value(x).map_err(|e| e.to_string())
}

fn share(v: Option<&Value>) -> Result<f64, String> {
    v.and_then(Value::as_f64)
        .filter(|s| (0.0..=1.0).contains(s))
        .ok_or_else(|| {
            "Give the stock share as a number from 0 to 1 (0.6 is 60% stocks).".to_string()
        })
}

/// `None` when `name` is not one of these tools.
pub(crate) fn call(app: &App, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let plan = || app.plan((app.clock)());
    Some(match name {
        "roth_conversions" => (|| {
            let age = a
                .get("untilAge")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .ok_or("Missing number argument \"untilAge\".")?;
            let (p, k) = plan()?;
            ser(fin_plan::quickplan::roth_explore(&p, &k, age)?)
        })(),
        "social_security_ages" => {
            plan().and_then(|(p, k)| ser(fin_plan::quickplan::ss_explore(&p, &k)?))
        }
        "history_replay" => (|| {
            let s = share(a.get("stockShare"))?;
            let (p, k) = plan()?;
            ser(fin_plan::quickplan::backtest(&p, &k, s)?)
        })(),
        "compare_mixes" => (|| {
            let list = a
                .get("stockShares")
                .and_then(Value::as_array)
                .ok_or("Missing list argument \"stockShares\".")?;
            if list.is_empty() || list.len() > MAX_MIXES {
                return Err(format!("Give 1 to {MAX_MIXES} stock shares."));
            }
            let shares = list
                .iter()
                .map(|v| share(Some(v)))
                .collect::<Result<Vec<_>, _>>()?;
            let (p, k) = plan()?;
            ser(fin_plan::quickplan::compare_mixes(&p, &k, &shares)?)
        })(),
        "budgets" => app.side_budgets(crate::mcp::side(a)).and_then(ser),
        "closed_months" => app.closed_months().and_then(ser),
        "plan_check" => app.plan_check().and_then(ser),
        "month_close_check" => a
            .get("month")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing text argument \"month\".".to_string())
            .and_then(|m| ser(app.month_close_check(m)?)),
        "watch_lists" => app.watch_lists().and_then(ser),
        "cancel_list" => app.cancel_marks().and_then(ser),
        "holdings" => app.holdings().and_then(ser),
        "estimated_payments" => (|| {
            let year = a
                .get("year")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .ok_or("Missing number argument \"year\".")?;
            let (federal, state) = app.paid_for_year(year);
            Ok(json!({
                "payments": ser(app.estimated_payments(year))?,
                "federalPaidCents": federal,
                "statePaidCents": state,
            }))
        })(),
        "gain_harvesting" => (|| {
            let filing = serde_json::from_value(a.get("filing").cloned().unwrap_or(Value::Null))
                .map_err(|_| {
                    "filing must be single, married_joint, married_separate or head_of_household."
                })?;
            let income = a
                .get("incomeCents")
                .and_then(Value::as_i64)
                .ok_or("Missing number argument \"incomeCents\".")?;
            let gains = a.get("gainsCents").and_then(Value::as_i64).unwrap_or(0);
            let size = a
                .get("householdSize")
                .and_then(Value::as_i64)
                .ok_or("Missing number argument \"householdSize\".")?;
            ser(fin_plan::harvest::plan_cents(filing, income, gains, size)?)
        })(),
        _ => return None,
    })
}
