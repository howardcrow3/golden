//! The second set of assistant (MCP) tools: transactions, questions, what-ifs, scenarios,
//! goals, tax, Schedule C, documents and the household. Like the first set, they only read:
//! what-ifs and scenario comparisons are worked out and returned, never saved.
use crate::App;
use serde_json::{json, Value};

/// Most transactions one call returns.
pub const MAX_TXNS: usize = 200;
/// Simulated futures per plan in a what-if or comparison (the same as the app's quick runs).
const RUNS: usize = 200;

pub(crate) fn list() -> Vec<Value> {
    let s = |props: Value, req: &[&str]| json!({"type":"object","properties":props,"required":req});
    let day = json!({"type":"string","description":"YYYY-MM-DD"});
    vec![
        json!({"name":"transactions","description":"Transactions between two dates, newest first, optionally filtered by words in the payee, memo, note or tags, by category (a parent category includes its subcategories), or to those with no category yet. Lines marked refunded, partialRefund or in a transfer are already netted out of income and spending.",
               "inputSchema":s(json!({"from":day,"to":day,"search":{"type":"string"},"category":{"type":"string"},
                                     "onlyUncategorized":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":MAX_TXNS}}),&["from","to"])}),
        json!({"name":"ask","description":"Answer a plain-English question about spending, income, saving, net worth or balances (for example \"how much did we spend on groceries last month?\") from the ledger, with the numbers and biggest transactions behind it.",
               "inputSchema":s(json!({"question":{"type":"string"}}),&["question"])}),
        json!({"name":"what_if","description":"Try a change to the retirement plan in plain English (\"what if I retire at 62\", \"spend $80k a year\", \"move to Florida\", \"a bonus of $50k in 2028\") and get the plan before and after. Nothing is saved; the person can keep it in Golden's What if page.",
               "inputSchema":s(json!({"question":{"type":"string"},"onScenario":{"type":"integer","description":"Optional saved scenario id to build on"}}),&["question"])}),
        json!({"name":"scenarios","description":"The saved what-if scenarios, with their ids and what each changes.","inputSchema":s(json!({}),&[])}),
        json!({"name":"compare_scenarios","description":"The current plan side by side with up to three saved scenarios. Nothing is saved.",
               "inputSchema":s(json!({"ids":{"type":"array","items":{"type":"integer"},"minItems":1,"maxItems":crate::scenarios::MAX_COMPARE}}),&["ids"])}),
        json!({"name":"goals","description":"Savings goals with target, saved so far, date and the monthly amount still needed (cents).","inputSchema":s(json!({}),&[])}),
        json!({"name":"tax_estimate","description":"Federal, state and payroll tax on a year of wages (2026 rules), with effective and marginal rates. state is a two-letter code.",
               "inputSchema":s(json!({"wagesCents":{"type":"integer","minimum":0},"filing":{"type":"string","enum":["single","married_joint","married_separate","head_of_household"]},
                                     "state":{"type":"string","minLength":2,"maxLength":2}}),&["wagesCents","filing","state"])}),
        json!({"name":"schedule_c","description":"The business side's income and expenses for a year on IRS Schedule C lines, with net profit (cents). Empty unless the person uses Golden's business side.",
               "inputSchema":s(json!({"year":{"type":"integer","minimum":2000,"maximum":2100}}),&["year"])}),
        json!({"name":"quarterly_estimate","description":"This year's estimated quarterly tax payments for the business profit, and what has been paid.","inputSchema":s(json!({}),&[])}),
        json!({"name":"withholding_check","description":"Whether tax withheld from paychecks is on track for this year's estimated tax.","inputSchema":s(json!({}),&[])}),
        json!({"name":"documents","description":"Documents in Golden's vault (tax forms, statements, receipts) with their kind, year and the fields read from them. Optional words to search for. File contents are not returned.",
               "inputSchema":s(json!({"query":{"type":"string"}}),&[])}),
        json!({"name":"household","description":"The saved household the plan uses: people and birth years, income streams, balances, spending and the assumptions with their options and likelihoods.","inputSchema":s(json!({}),&[])}),
        json!({"name":"category_tree","description":"Spending and income by category for the week, month, quarter or year containing a day, as parent categories with their subcategories rolled up into them (each dollar counted once), with budgets. Transfers and hidden categories are listed as excluded.",
               "inputSchema":s(json!({"day":day,"grain":{"type":"string","enum":["week","month","quarter","year"]}}),&["day"])}),
        json!({"name":"progress","description":"How actual net worth is tracking against the plan since tracking started, if the person turned it on.","inputSchema":s(json!({}),&[])}),
    ]
}

fn text<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing text argument \"{k}\"."))
}

fn ser<T: serde::Serialize>(x: T) -> Result<Value, String> {
    serde_json::to_value(x).map_err(|e| e.to_string())
}

/// `None` when `name` is not one of these tools.
pub(crate) fn call(app: &App, name: &str, a: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "transactions" => transactions(app, a),
        "ask" => text(a, "question").and_then(|q| ser(app.ask(q)?)),
        "what_if" => what_if(app, a),
        "scenarios" => app.list_scenarios().and_then(ser),
        "compare_scenarios" => compare(app, a),
        "goals" => app.goals().and_then(ser),
        "tax_estimate" => tax(a),
        "schedule_c" => a
            .get("year")
            .and_then(Value::as_i64)
            .and_then(|y| i32::try_from(y).ok())
            .ok_or_else(|| "Missing number argument \"year\".".to_string())
            .and_then(|y| ser(app.schedule_c(y)?)),
        "quarterly_estimate" => app.quarterly_estimate().and_then(ser),
        "withholding_check" => app.withholding_check().and_then(ser),
        "documents" => app
            .vault_list(a.get("query").and_then(Value::as_str).unwrap_or(""))
            .and_then(ser),
        "household" => app.viewed_household().and_then(ser),
        "progress" => app.progress().and_then(ser),
        "category_tree" => text(a, "day").and_then(|d| {
            let g = a.get("grain").and_then(Value::as_str).unwrap_or("month");
            ser(app.category_overview(d, g, None)?)
        }),
        _ => return None,
    })
}

fn transactions(app: &App, a: &Value) -> Result<Value, String> {
    let limit = match a.get("limit") {
        None | Some(Value::Null) => 50,
        Some(v) => {
            v.as_u64()
                .filter(|n| (1..=MAX_TXNS as u64).contains(n))
                .ok_or(format!("Choose a limit between 1 and {MAX_TXNS}."))? as usize
        }
    };
    let only_un = a
        .get("onlyUncategorized")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let words: Vec<String> = a
        .get("search")
        .and_then(Value::as_str)
        .unwrap_or("")
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let category = a
        .get("category")
        .and_then(Value::as_str)
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty());
    // A parent category also matches its subcategories.
    let parents = app.category_parents();
    let in_cat = |name: &str, c: &str| {
        name.to_lowercase() == c || parents.get(name).is_some_and(|p| p.to_lowercase() == c)
    };
    let rows: Vec<_> = app
        .transactions(text(a, "from")?, text(a, "to")?, only_un)?
        .into_iter()
        .filter(|t| {
            let hay =
                format!("{} {} {} {}", t.payee, t.memo, t.note, t.tags.join(" ")).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .filter(|t| match &category {
            None => true,
            Some(c) => {
                t.category.as_deref().is_some_and(|n| in_cat(n, c))
                    || t.splits.iter().any(|s| in_cat(&s.category, c))
            }
        })
        .collect();
    let matched = rows.len();
    let shown: Vec<_> = rows.into_iter().take(limit).collect();
    Ok(json!({
        "matched": matched,
        "shown": shown.len(),
        "note": if matched > shown.len() { "More lines matched than were returned: narrow the dates or raise the limit." } else { "" },
        "transactions": ser(shown)?,
    }))
}

fn what_if(app: &App, a: &Value) -> Result<Value, String> {
    let on = match a.get("onScenario") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("onScenario must be a scenario id.")?,
        ),
    };
    let prep = app.prepare_whatif_on(text(a, "question")?, (app.clock)(), on)?;
    ser(prep.run(RUNS)?)
}

fn compare(app: &App, a: &Value) -> Result<Value, String> {
    let ids: Vec<u32> = a
        .get("ids")
        .and_then(Value::as_array)
        .ok_or("Missing list argument \"ids\".")?
        .iter()
        .map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
        .collect::<Option<_>>()
        .ok_or("ids must be scenario ids.")?;
    ser(app.prepare_compare(&ids, (app.clock)())?.run(RUNS)?)
}

fn tax(a: &Value) -> Result<Value, String> {
    let req: fin_plan::estimate::TaxRequest = serde_json::from_value(json!({
        "wagesCents": a.get("wagesCents").cloned().unwrap_or(Value::Null),
        "filing": a.get("filing").cloned().unwrap_or(Value::Null),
        "state": a.get("state").and_then(Value::as_str).map(str::to_uppercase),
    }))
    .map_err(|_| "Give wagesCents (a whole number), filing (single, married_joint, married_separate or head_of_household) and a two-letter state.".to_string())?;
    ser(fin_plan::estimate::estimate(&req)?)
}
