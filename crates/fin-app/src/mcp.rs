//! A read-only Model Context Protocol server core (JSON-RPC 2.0, one message per line).
//!
//! `handle` takes one request line and returns the response line, or `None` for notifications.
//! It is deliberately read-only: no tool can import, change, delete or unlock anything, so an
//! assistant pointed at Golden can look at the numbers but never alter them. Transport (stdio)
//! lives in the caller.
//!
//! Assistant access is off until the person turns it on in Settings, Assistants: until then every
//! tool call answers with how to turn it on. Each call is written to a short log on this
//! computer (tool name, time, whether it worked; never the answer) so the person can see what an
//! assistant read. Turning access on is listed on the Connections page and ends Private mode,
//! because a cloud assistant sends what it reads to its own service.
use crate::App;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Protocol versions this server speaks, newest first. A client asking for one of these gets
/// it back; anything else gets the newest.
pub const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Remembered choice: "on" lets assistants read Golden's data. Anything else means off.
pub const ENABLED_KEY: &str = "mcp_enabled";
/// The last calls assistants made (JSON list, newest first).
pub const LOG_KEY: &str = "mcp_log";
/// How many calls the log keeps.
pub const LOG_KEEP: usize = 50;

/// What the server tells an assistant about Golden when it connects.
const INSTRUCTIONS: &str = "Golden is a personal finance and retirement planner that keeps the person's data on their own computer. Amounts are whole cents (divide by 100 for dollars); dates are YYYY-MM-DD. Transfers between the person's own accounts, refunds and duplicates are already netted out, so never add them back. Golden's figures are estimates for education, not financial, tax or legal advice: say so when it matters.";

/// Ready-made requests an assistant app can offer (name, title, description, text).
pub const PROMPTS: &[(&str, &str, &str, &str)] = &[
    ("monthly_review", "Review last month", "Spending, income and budgets for the last full month, with what stood out.",
     "Using Golden, review my last full month: income, spending by category against my budgets, anything unusual from insights, and recurring charges I might cancel. Keep it short and concrete, with dollar amounts."),
    ("retirement_checkup", "Retirement checkup", "How the retirement plan looks now and the changes that would help most.",
     "Using Golden, check my retirement plan: the chance it works, when I could retire, how much I can safely spend, and Social Security timing. Then try two or three what-ifs that might help and compare them. Remind me these are estimates, not advice."),
    ("tidy_categories", "Tidy up categories", "Find transactions with no category and suggest one for each, for approval in Golden.",
     "Using Golden, find my transactions from the last 90 days that have no category. For each merchant, propose a category (with remember on when the merchant is clear-cut) and give a one-line reason. I'll approve them in Golden."),
    ("tax_check", "Tax check", "This year's tax picture: withholding, estimated payments and the business side.",
     "Using Golden, check my taxes for this year: whether withholding is on track, estimated payments made and due, and if I have a business side, the Schedule C profit and quarterly estimate. Point out anything I should act on before the next deadline."),
];

/// The message a tool call gets while access is off.
pub const OFF_MESSAGE: &str = "Assistant access is off in Golden. To let this assistant read your Golden data, open Golden, go to Settings, Assistants, and turn on \"Let AI assistants read my Golden data\".";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    /// Seconds since 1970 (UTC).
    pub at: i64,
    pub tool: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssistantAccess {
    pub enabled: bool,
    /// Newest first.
    pub log: Vec<LogEntry>,
    /// Assistants may suggest changes for the person to approve.
    pub suggest: bool,
    /// Suggestions, newest first: every pending one, then the latest decided ones.
    pub proposals: Vec<crate::proposals::Proposal>,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl App {
    /// Whether assistants may read Golden's data, and what they read lately.
    pub fn assistant_access(&self) -> Result<AssistantAccess, String> {
        Ok(AssistantAccess {
            enabled: self.assistant_access_on()?,
            log: self.assistant_log()?,
            suggest: self.suggestions_allowed()?,
            proposals: self.proposals()?.into_iter().take(40).collect(),
        })
    }

    pub(crate) fn assistant_access_on(&self) -> Result<bool, String> {
        Ok(self
            .db
            .get_setting(ENABLED_KEY)
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some("on"))
    }

    /// Turn assistant access on or off. Allowed in every licence state, like other privacy
    /// choices, so a person can always turn it off.
    pub fn set_assistant_access(&self, on: bool) -> Result<AssistantAccess, String> {
        self.db
            .set_setting(ENABLED_KEY, if on { "on" } else { "off" })
            .map_err(|e| e.to_string())?;
        self.assistant_access()
    }

    /// Forget the record of what assistants read.
    pub fn clear_assistant_log(&self) -> Result<AssistantAccess, String> {
        self.db
            .set_setting(LOG_KEY, "[]")
            .map_err(|e| e.to_string())?;
        self.assistant_access()
    }

    fn assistant_log(&self) -> Result<Vec<LogEntry>, String> {
        Ok(self
            .db
            .get_setting(LOG_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    fn note_assistant_call(&self, tool: &str, ok: bool) {
        let mut log = self.assistant_log().unwrap_or_default();
        log.insert(
            0,
            LogEntry {
                at: now_secs(),
                tool: tool.chars().take(64).collect(),
                ok,
            },
        );
        log.truncate(LOG_KEEP);
        if let Ok(s) = serde_json::to_string(&log) {
            // Logging must never stop an answer.
            let _ = self.db.set_setting(LOG_KEY, &s);
        }
    }
}

fn base_tools() -> Value {
    let s = |props: Value, req: &[&str]| json!({"type":"object","properties":props,"required":req});
    json!([
        {"name":"accounts","description":"List accounts with balances (cents).","inputSchema":s(json!({}),&[])},
        {"name":"balance_sheet","description":"Assets, debts and net worth (cents).","inputSchema":s(json!({}),&[])},
        {"name":"cash_flow","description":"Income, spending and net per period between two dates.",
         "inputSchema":s(json!({"from":{"type":"string","description":"YYYY-MM-DD"},"to":{"type":"string","description":"YYYY-MM-DD"},
                                "grain":{"type":"string","enum":["week","month","quarter","year"]},"side":{"type":"string","enum":["all","personal","business"],"description":"With the business side turned on: one side only. Leave out for everything."}}),&["from","to","grain"])},
        {"name":"categories","description":"Spending (or income) by category for the period containing a day, one row per category as filed (use category_tree for parents with subcategories rolled up).",
         "inputSchema":s(json!({"day":{"type":"string"},"grain":{"type":"string","enum":["week","month","quarter","year"]},"income":{"type":"boolean"},"side":{"type":"string","enum":["all","personal","business"],"description":"With the business side turned on: one side only. Leave out for everything."}}),&["day","grain"])},
        {"name":"budget_status","description":"Budget vs spending per category for the period containing a day.",
         "inputSchema":s(json!({"day":{"type":"string"},"grain":{"type":"string","enum":["week","month","quarter","year"]},"side":{"type":"string","enum":["all","personal","business"],"description":"With the business side turned on: one side only. Leave out for everything."}}),&["day","grain"])},
        {"name":"forecast","description":"Monthly projection from the household's own history.",
         "inputSchema":s(json!({"months":{"type":"integer","minimum":1,"maximum":60}}),&["months"])},
        {"name":"recurring","description":"Recurring payments and paychecks found in a date range, biggest yearly amount first.",
         "inputSchema":s(json!({"from":{"type":"string"},"to":{"type":"string"}}),&["from","to"])},
        {"name":"debt_plan","description":"Payoff time and interest for the debts that have a rate and minimum, with a monthly extra payment (cents).",
         "inputSchema":s(json!({"extraCents":{"type":"integer","minimum":0}}),&["extraCents"])},
        {"name":"insights","description":"Plain-language observations about the last full month.","inputSchema":s(json!({}),&[])},
        {"name":"net_worth_history","description":"Net worth at each of the last N month-ends (cents), oldest first.",
         "inputSchema":s(json!({"months":{"type":"integer","minimum":1,"maximum":120}}),&["months"])},
        {"name":"suggest_allocation","description":"Suggested split of a yearly savings amount (cents).",
         "inputSchema":s(json!({"yearlySavingsCents":{"type":"integer","minimum":0}}),&["yearlySavingsCents"])},
        {"name":"retirement_plan","description":"The saved household's retirement plan: chance it works, milestones, heads-ups, what is left for heirs (cents). Nothing is changed.","inputSchema":s(json!({}),&[])},
        {"name":"safe_spend","description":"The most the household can spend a year (cents, today's dollars) while the plan works in the given share of simulated futures.",
         "inputSchema":s(json!({"target":{"type":"number","minimum":0.5,"maximum":0.99}}),&["target"])},
        {"name":"retire_when","description":"The earliest retirement age at which the plan works in the given share of simulated futures.",
         "inputSchema":s(json!({"target":{"type":"number","minimum":0.5,"maximum":0.99}}),&["target"])},
        {"name":"investment_checkup","description":"The saved holdings against a target mix, with fees and concentration flags.",
         "inputSchema":s(json!({"risk":{"type":"string","enum":["conservative","moderate","aggressive"]}}),&["risk"])}
    ])
}

/// Every tool. Reading tools are marked read-only; all are marked as not reaching outside this computer.
fn tools() -> Value {
    let mut list = base_tools();
    if let Some(all) = list.as_array_mut() {
        all.extend(crate::mcp_tools::list());
        all.extend(crate::mcp_plan::list());
        for t in all.iter_mut() {
            t["annotations"] = json!({"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false});
        }
        // Suggestions carry their own hints: they store a proposal, though they change nothing.
        all.extend(crate::mcp_suggest::list());
    }
    list
}

fn text<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing text argument \"{k}\"."))
}

/// The optional business/personal side; "all" or nothing means both.
pub(crate) fn side(a: &Value) -> Option<&str> {
    a.get("side")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && *s != "all")
}

fn number(a: &Value, k: &str) -> Result<f64, String> {
    a.get(k)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("Missing number argument \"{k}\"."))
}

fn call(app: &App, name: &str, a: &Value) -> Result<Value, String> {
    match name {
        "accounts" => ser(app.accounts()?),
        "balance_sheet" => ser(app.balance_sheet()?),
        "cash_flow" => ser(app.side_cash_flow_str(
            text(a, "from")?,
            text(a, "to")?,
            text(a, "grain")?,
            side(a),
        )?),
        "categories" => ser(app.side_categories_str(
            text(a, "day")?,
            text(a, "grain")?,
            a.get("income").and_then(Value::as_bool).unwrap_or(false),
            side(a),
        )?),
        "budget_status" => {
            ser(app.side_budget_status(text(a, "day")?, text(a, "grain")?, side(a))?)
        }
        "debt_plan" => ser(app.debt_plan(
            a.get("extraCents")
                .and_then(Value::as_i64)
                .ok_or("Missing number argument \"extraCents\".")?,
        )?),
        "net_worth_history" => {
            let m = a
                .get("months")
                .and_then(Value::as_u64)
                .ok_or("Missing number argument \"months\".")?;
            ser(app.net_worth_history(
                u32::try_from(m).map_err(|_| "Choose between 1 and 120 months.")?,
            )?)
        }
        "insights" => ser(app.insights()?),
        "recurring" => ser(app.recurring(text(a, "from")?, text(a, "to")?)?),
        "forecast" => {
            let m = a
                .get("months")
                .and_then(Value::as_u64)
                .ok_or("Missing number argument \"months\".")?;
            ser(app.forecast(u32::try_from(m).map_err(|_| "Choose between 1 and 60 months.")?)?)
        }
        "suggest_allocation" => {
            let c = a
                .get("yearlySavingsCents")
                .and_then(Value::as_i64)
                .ok_or("Missing number argument \"yearlySavingsCents\".")?;
            ser(app.suggest_allocation(c)?)
        }
        "retirement_plan" => {
            let (plan, picks) = app.plan((app.clock)())?;
            let r = fin_plan::quickplan::run_plan(&plan, &picks, 200)?;
            ser(serde_json::json!({
                "successRate": r.success_rate,
                "depletedYear": r.depleted_year,
                "milestones": r.milestones,
                "alerts": r.alerts,
                "legacy": r.legacy,
                "selfEmployedLimits": r.self_employed_limits,
            }))
        }
        "safe_spend" => {
            let (plan, picks) = app.plan((app.clock)())?;
            ser(fin_plan::quickplan::safe_spend(
                &plan,
                &picks,
                number(a, "target")?,
            )?)
        }
        "retire_when" => ser(crate::retire_when::scan(
            &app.viewed_household()?,
            (app.clock)(),
            number(a, "target")?,
            200,
        )?),
        "investment_checkup" => {
            let risk = serde_json::from_value(
                a.get("risk")
                    .cloned()
                    .ok_or("Missing text argument \"risk\".")?,
            )
            .map_err(|_| "Risk must be conservative, moderate or aggressive.".to_string())?;
            ser(app.investment_checkup(risk)?)
        }
        _ => crate::mcp_tools::call(app, name, a)
            .or_else(|| crate::mcp_plan::call(app, name, a))
            .or_else(|| crate::mcp_suggest::call(app, name, a))
            .unwrap_or_else(|| Err(format!("Unknown tool \"{name}\"."))),
    }
}

fn ser<T: serde::Serialize>(x: T) -> Result<Value, String> {
    serde_json::to_value(x).map_err(|e| e.to_string())
}

fn reply(id: &Value, result: Value) -> String {
    json!({"jsonrpc":"2.0","id":id,"result":result}).to_string()
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}).to_string()
}

/// Handle one JSON-RPC line. `None` means nothing to send back (a notification).
pub fn handle(app: &App, line: &str) -> Option<String> {
    respond(line, |name, args| {
        if !app.assistant_access_on()? {
            return Err(OFF_MESSAGE.into());
        }
        let r = call(app, name, args);
        app.note_assistant_call(name, r.is_ok());
        r
    })
}

/// Answer for a Golden that can't serve data at all (no database yet, or it would not open):
/// the assistant connects, sees the tools, and each call explains `reason`.
pub fn handle_unavailable(reason: &str, line: &str) -> Option<String> {
    respond(line, |_, _| Err(reason.to_string()))
}

fn respond(line: &str, run: impl FnOnce(&str, &Value) -> Result<Value, String>) -> Option<String> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Some(error(&Value::Null, -32700, "Parse error")),
    };
    let Some(method) = req.get("method").and_then(Value::as_str) else {
        return Some(error(
            req.get("id").unwrap_or(&Value::Null),
            -32600,
            "Invalid request",
        ));
    };
    let Some(id) = req.get("id") else {
        return None; // notification, e.g. notifications/initialized
    };
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = PROTOCOLS
                .iter()
                .find(|v| Some(**v) == asked)
                .unwrap_or(&PROTOCOLS[0]);
            reply(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}, "prompts": {"listChanged": false}},
                    "serverInfo": {"name": "golden", "title": "Golden", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS
                }),
            )
        }
        "ping" => reply(id, json!({})),
        "tools/list" => reply(id, json!({"tools": tools()})),
        "prompts/list" => reply(
            id,
            json!({"prompts": PROMPTS.iter().map(|(name, title, description, _)| json!({"name": name, "title": title, "description": description})).collect::<Vec<_>>()}),
        ),
        "prompts/get" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            match PROMPTS.iter().find(|p| p.0 == name) {
                Some((_, _, description, text)) => reply(
                    id,
                    json!({"description": description, "messages": [{"role": "user", "content": {"type": "text", "text": text}}]}),
                ),
                None => error(id, -32602, "Unknown prompt"),
            }
        }
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match run(name, &args) {
                Ok(v) => reply(
                    id,
                    json!({"content":[{"type":"text","text":v.to_string()}],"isError":false}),
                ),
                // Tool failures are results the model can read, not protocol errors.
                Err(e) => reply(
                    id,
                    json!({"content":[{"type":"text","text":e}],"isError":true}),
                ),
            }
        }
        _ => error(id, -32601, "Method not found"),
    })
}

/// Where the desktop app keeps its data, so `golden --mcp` finds the same database the window
/// uses. Mirrors the per-OS folder Tauri picks for the app identifier.
pub fn data_dir(
    os: &str,
    identifier: &str,
    env: impl Fn(&str) -> Option<String>,
) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let base = match os {
        "macos" => PathBuf::from(env("HOME")?).join("Library/Application Support"),
        "windows" => PathBuf::from(env("APPDATA")?),
        _ => match env("XDG_DATA_HOME") {
            Some(x) if !x.is_empty() => PathBuf::from(x),
            _ => PathBuf::from(env("HOME")?).join(".local/share"),
        },
    };
    Some(base.join(identifier))
}

/// Serve MCP over any line-oriented reader/writer (stdin/stdout in practice).
pub fn serve(
    app: &App,
    input: impl std::io::BufRead,
    output: impl std::io::Write,
) -> std::io::Result<()> {
    serve_with(input, output, |line| handle(app, line))
}

/// Serve the unavailable answer (see `handle_unavailable`) over a reader/writer.
pub fn serve_unavailable(
    reason: &str,
    input: impl std::io::BufRead,
    output: impl std::io::Write,
) -> std::io::Result<()> {
    serve_with(input, output, |line| handle_unavailable(reason, line))
}

fn serve_with(
    input: impl std::io::BufRead,
    mut output: impl std::io::Write,
    answer: impl Fn(&str) -> Option<String>,
) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// How an assistant app should start this copy of Golden, and whether Claude Desktop already
/// does. Built from plain inputs so it can be tested on any OS.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSetup {
    /// The program an assistant should start.
    pub command: String,
    pub args: Vec<String>,
    /// A complete Claude Desktop config with only Golden in it, to copy.
    pub config_json: String,
    /// Where Claude Desktop keeps its config on this OS.
    pub claude_config_path: Option<String>,
    /// True when that file already starts this copy of Golden.
    pub claude_has_golden: bool,
    /// A plain-words problem with where Golden is running from, if any.
    pub warning: Option<String>,
}

/// Where Claude Desktop keeps `claude_desktop_config.json`, when it isn't the Store (MSIX)
/// build on Windows. See `claude_config_path_with`.
pub fn claude_config_path(
    os: &str,
    env: impl Fn(&str) -> Option<String>,
) -> Option<std::path::PathBuf> {
    claude_config_path_with(os, env, &[])
}

/// Where Claude Desktop reads `claude_desktop_config.json`. On Windows the packaged (MSIX)
/// build reads a private copy under `%LOCALAPPDATA%\Packages\Claude_<id>\LocalCache\Roaming\Claude`
/// and ignores `%APPDATA%\Claude`, so when `windows_packages` (the folder names in
/// `%LOCALAPPDATA%\Packages`) holds a `Claude_` package, that copy wins.
pub fn claude_config_path_with(
    os: &str,
    env: impl Fn(&str) -> Option<String>,
    windows_packages: &[String],
) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let dir = match os {
        "macos" => PathBuf::from(env("HOME")?).join("Library/Application Support/Claude"),
        "windows" => {
            let mut packaged: Vec<&String> = windows_packages
                .iter()
                .filter(|n| n.starts_with("Claude_"))
                .collect();
            packaged.sort();
            match (packaged.first(), env("LOCALAPPDATA")) {
                (Some(pkg), Some(local)) => PathBuf::from(local)
                    .join("Packages")
                    .join(pkg.as_str())
                    .join("LocalCache")
                    .join("Roaming")
                    .join("Claude"),
                _ => PathBuf::from(env("APPDATA")?).join("Claude"),
            }
        }
        _ => match env("XDG_CONFIG_HOME") {
            Some(x) if !x.is_empty() => PathBuf::from(x).join("Claude"),
            _ => PathBuf::from(env("HOME")?).join(".config/Claude"),
        },
    };
    Some(dir.join("claude_desktop_config.json"))
}

fn server_entry(exe: &str) -> Value {
    json!({"command": exe, "args": ["--mcp"]})
}

/// `existing` (a Claude Desktop config, or None when there is none yet) with Golden added or
/// updated under `mcpServers.golden`. Everything else in the file is kept. Refuses a file that
/// isn't a JSON object rather than overwrite it.
pub fn add_to_claude_config(existing: Option<&str>, exe: &str) -> Result<String, String> {
    let mut v: Value = match existing.map(str::trim) {
        None | Some("") => json!({}),
        Some(text) => serde_json::from_str(text).map_err(|_| {
            "Claude Desktop's settings file isn't valid JSON, so Golden left it alone. Fix or remove it, or add Golden by hand.".to_string()
        })?,
    };
    let obj = v.as_object_mut().ok_or(
        "Claude Desktop's settings file isn't in the expected shape, so Golden left it alone.",
    )?;
    let servers = obj.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers.as_object_mut().ok_or(
        "Claude Desktop's mcpServers setting isn't in the expected shape, so Golden left it alone.",
    )?;
    servers.insert("golden".into(), server_entry(exe));
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

/// True when the config text starts `exe --mcp` as a server.
pub fn claude_config_has(existing: &str, exe: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(existing) else {
        return false;
    };
    v.get("mcpServers")
        .and_then(Value::as_object)
        .map(|s| {
            s.values().any(|e| {
                e.get("command").and_then(Value::as_str) == Some(exe)
                    && e.get("args")
                        .and_then(Value::as_array)
                        .is_some_and(|a| a.iter().any(|x| x == "--mcp"))
            })
        })
        .unwrap_or(false)
}

/// Setup details for `exe`, given the text of Claude Desktop's config if it exists.
pub fn assistant_setup(
    exe: &str,
    claude_path: Option<&str>,
    claude_text: Option<&str>,
) -> AssistantSetup {
    let warning = if exe.contains("AppTranslocation") || exe.starts_with("/Volumes/") {
        Some("Golden is running from the disk image or a temporary place. Move Golden to your Applications folder and open it from there, so the assistant can find it after a restart.".to_string())
    } else {
        None
    };
    AssistantSetup {
        command: exe.to_string(),
        args: vec!["--mcp".into()],
        config_json: serde_json::to_string_pretty(
            &json!({"mcpServers": {"golden": server_entry(exe)}}),
        )
        .unwrap_or_default(),
        claude_config_path: claude_path.map(str::to_string),
        claude_has_golden: claude_text.is_some_and(|t| claude_config_has(t, exe)),
        warning,
    }
}
