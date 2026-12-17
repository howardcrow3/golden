//! Assistant (MCP) tools that suggest changes. None changes anything: each stores a proposal
//! (see `proposals`) that the person approves or declines in Golden.
use crate::proposals::ProposedChange;
use crate::App;
use serde_json::{json, Value};

pub(crate) fn list() -> Vec<Value> {
    let s = |props: Value, req: &[&str]| json!({"type":"object","properties":props,"required":req});
    let reason = json!({"type":"string","description":"One sentence for the person on why you suggest this."});
    let hints = json!({"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false});
    let mut tools = vec![
        json!({"name":"propose_category","description":"Suggest a category for a transaction (ids come from the transactions tool). With remember, Golden also files that merchant this way from now on. Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"txnId":{"type":"integer"},"category":{"type":"string"},"remember":{"type":"boolean"},"reason":reason}),&["txnId","category","reason"])}),
        json!({"name":"propose_note","description":"Suggest a note and comma-separated tags for a transaction, replacing its current ones. Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"txnId":{"type":"integer"},"note":{"type":"string"},"tags":{"type":"string"},"reason":reason}),&["txnId","note","reason"])}),
        json!({"name":"propose_goal","description":"Suggest a savings goal (a goal with the same name is updated). Amounts in cents, date YYYY-MM-DD. Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"name":{"type":"string"},"targetCents":{"type":"integer","minimum":1},"savedCents":{"type":"integer","minimum":0},"byDate":{"type":"string"},"reason":reason}),&["name","targetCents","byDate","reason"])}),
        json!({"name":"propose_budget","description":"Suggest a monthly budget for a spending category in cents (0 removes it; category \"total\" is the overall budget). Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"category":{"type":"string"},"monthlyCents":{"type":"integer","minimum":0},"reason":reason}),&["category","monthlyCents","reason"])}),
        json!({"name":"propose_scenario","description":"Suggest saving a what-if (in the words the what_if tool understands) as a named scenario. Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"name":{"type":"string"},"question":{"type":"string"},"reason":reason}),&["name","question","reason"])}),
        json!({"name":"propose_cancel_mark","description":"Suggest putting a regular payment (payee as the recurring tool shows it) on the person's list of payments to cancel, or taking it off. Golden never contacts the merchant. Nothing changes until the person approves it in Golden.",
               "inputSchema":s(json!({"payee":{"type":"string"},"on":{"type":"boolean"},"reason":reason}),&["payee","reason"])}),
    ];
    for t in &mut tools {
        t["annotations"] = hints.clone();
    }
    tools.push(json!({"name":"suggestions","description":"Your recent suggestions and whether the person approved, declined or is still deciding.",
        "inputSchema":s(json!({}),&[]),
        "annotations":{"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}}));
    tools
}

fn text(a: &Value, k: &str) -> Result<String, String> {
    a.get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("Missing text argument \"{k}\"."))
}

fn int(a: &Value, k: &str) -> Result<i64, String> {
    a.get(k)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("Missing number argument \"{k}\"."))
}

/// `None` when `name` is not one of these tools.
pub(crate) fn call(app: &App, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let change = match name {
        "suggestions" => {
            return Some(app.proposals().and_then(|ps| {
                serde_json::to_value(ps.into_iter().take(20).collect::<Vec<_>>())
                    .map_err(|e| e.to_string())
            }))
        }
        "propose_category" => (|| {
            Ok(ProposedChange::Category {
                txn_id: int(a, "txnId")?,
                category: text(a, "category")?,
                remember: a.get("remember").and_then(Value::as_bool).unwrap_or(false),
            })
        })(),
        "propose_note" => (|| {
            Ok(ProposedChange::Note {
                txn_id: int(a, "txnId")?,
                note: text(a, "note")?,
                tags: a.get("tags").and_then(Value::as_str).unwrap_or("").into(),
            })
        })(),
        "propose_goal" => (|| {
            Ok(ProposedChange::Goal {
                goal: crate::goals::Goal {
                    id: String::new(),
                    name: text(a, "name")?,
                    target_cents: int(a, "targetCents")?,
                    saved_cents: a.get("savedCents").and_then(Value::as_i64).unwrap_or(0),
                    by_date: text(a, "byDate")?,
                    ..Default::default()
                },
            })
        })(),
        "propose_budget" => (|| {
            Ok(ProposedChange::Budget {
                category: text(a, "category")?,
                monthly_cents: int(a, "monthlyCents")?,
            })
        })(),
        "propose_scenario" => (|| {
            Ok(ProposedChange::Scenario {
                name: text(a, "name")?,
                question: text(a, "question")?,
            })
        })(),
        "propose_cancel_mark" => text(a, "payee").map(|payee| ProposedChange::CancelMark {
            payee,
            on: a.get("on").and_then(Value::as_bool).unwrap_or(true),
        }),
        _ => return None,
    };
    Some(change.and_then(|c| {
        let reason = a.get("reason").and_then(Value::as_str).unwrap_or("");
        let p = app.propose(c, reason)?;
        Ok(json!({
            "suggestionId": p.id,
            "status": "waiting for the person",
            "summary": p.summary,
            "next": "Tell the person the suggestion is waiting in Golden for their OK. Nothing has changed yet. The suggestions tool shows whether they approved it.",
        }))
    }))
}
