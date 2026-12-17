//! The task harness: a versioned prompt, a JSON Schema for the answer, and a runner that
//! renders the prompt, constrains the model with a grammar compiled from the schema, parses and
//! validates the output, and retries once with the error when the model still gets it wrong.
//! Ported from CeeVee's `ceevee-ai` task framework (blocking, since Golden's chat is).
//!
//! Prompt text is compiled in. Change a prompt's text, bump its `version`.

use serde_json::Value;

use crate::backend::{GenerateRequest, TokenUsage};
use crate::grammar::json_schema_to_gbnf;
use crate::validate::validate;
use crate::worker::{ModelWorker, Priority};
use crate::{Error, Result};

/// How many times the model is asked before the task fails.
pub const MAX_ATTEMPTS: u32 = 2;

pub struct TaskSpec {
    pub id: &'static str,
    pub version: u32,
    /// Prompt text with `{{name}}` placeholders.
    pub prompt: &'static str,
    /// JSON Schema for the answer, as JSON text.
    pub schema: &'static str,
    pub max_tokens: u32,
    pub temperature: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskOutput {
    /// The model's raw text for the accepted attempt (valid against the schema).
    pub raw: String,
    pub attempts: u32,
    pub task_id: &'static str,
    pub version: u32,
}

/// Fill `{{name}}` placeholders. A missing variable or an unclosed placeholder is an error, so a
/// typo never reaches the model. Values are inserted as is and are not scanned again.
pub fn render(template: &str, vars: &[(&str, &str)]) -> Result<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| Error::Invalid("unclosed {{ in prompt template".into()))?;
        let name = after[..end].trim();
        let value = vars
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v)
            .ok_or_else(|| Error::Invalid(format!("prompt variable \"{name}\" not provided")))?;
        out.push_str(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

impl TaskSpec {
    pub fn schema_value(&self) -> Result<Value> {
        serde_json::from_str(self.schema)
            .map_err(|e| Error::Invalid(format!("task {} schema is not JSON: {e}", self.id)))
    }

    pub fn grammar(&self) -> Result<String> {
        json_schema_to_gbnf(&self.schema_value()?)
    }
}

/// Parse model text and check it against the schema. The error is worded for a retry prompt.
pub fn check_output(schema: &Value, raw: &str) -> std::result::Result<Value, String> {
    let value: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("not valid JSON: {e}"))?;
    validate(schema, &value)?;
    Ok(value)
}

/// Run a task on the model worker, blocking until it is done.
pub fn run_blocking(
    worker: &ModelWorker,
    spec: &TaskSpec,
    vars: &[(&str, &str)],
    priority: Priority,
) -> Result<TaskOutput> {
    run_blocking_metered(worker, spec, vars, priority).0
}

/// [`run_blocking`], with the tokens every attempt read and wrote added up (`None` when the
/// engine doesn't count them).
pub fn run_blocking_metered(
    worker: &ModelWorker,
    spec: &TaskSpec,
    vars: &[(&str, &str)],
    priority: Priority,
) -> (Result<TaskOutput>, Option<TokenUsage>) {
    let grammar = match spec.grammar() {
        Ok(g) => g,
        Err(e) => return (Err(e), None),
    };
    let mut total: Option<TokenUsage> = None;
    let out = run_with(spec, vars, |prompt| {
        let mut req = GenerateRequest::new(prompt);
        req.grammar = Some(grammar.clone());
        req.max_tokens = spec.max_tokens;
        req.temperature = spec.temperature;
        let job = worker.submit(priority, req, None);
        let usage = job.usage.clone();
        let res = job
            .result
            .blocking_recv()
            .map_err(|_| Error::Other("model worker stopped".into()))?;
        if let Some(t) = usage.lock().ok().and_then(|u| *u) {
            total = Some(total.unwrap_or_default().plus(t));
        }
        res
    });
    (out, total)
}

/// The harness on any engine: render the prompt, ask `generate`, check the answer against the
/// schema and ask once more with the problem when it does not fit. The cloud backend uses this
/// too, so a cloud answer is checked exactly like a local one.
pub fn run_with(
    spec: &TaskSpec,
    vars: &[(&str, &str)],
    mut generate: impl FnMut(&str) -> Result<String>,
) -> Result<TaskOutput> {
    let schema = spec.schema_value()?;
    let base = render(spec.prompt, vars)?;
    let mut prompt = base.clone();
    let mut last_problem = String::new();
    for attempt in 1..=MAX_ATTEMPTS {
        let raw = generate(&prompt)?;
        match check_output(&schema, &raw) {
            Ok(_) => {
                return Ok(TaskOutput {
                    raw,
                    attempts: attempt,
                    task_id: spec.id,
                    version: spec.version,
                })
            }
            Err(problem) => {
                prompt = format!(
                    "{base}\n\nYour previous answer was rejected: {problem}\nAnswer again with JSON that fixes this."
                );
                last_problem = problem;
            }
        }
    }
    Err(Error::Invalid(format!(
        "task {} failed after {MAX_ATTEMPTS} attempts: {last_problem}",
        spec.id
    )))
}

/// Turn a what-if question into plan changes. The caller (fin-app) builds the full prompt,
/// which holds only first names, retirement ages and the allowed choices, and still re-checks
/// every change before it reaches the plan.
pub const WHATIF: TaskSpec = TaskSpec {
    id: "whatif",
    version: 3,
    prompt: "{{input}}",
    schema: include_str!("../prompts/whatif.schema.json"),
    max_tokens: 400,
    temperature: 0.0,
};

/// File bank transactions into the app's categories from their descriptions alone. The caller
/// checks every id and category against what exists, and nothing is saved until the person accepts.
pub const CATEGORIZE: TaskSpec = TaskSpec {
    id: "categorize",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/categorize.schema.json"),
    max_tokens: 900,
    temperature: 0.0,
};

/// Read the top of a statement for the bank's name and the account's last four digits, to name and
/// file the original. The caller only uses what passes its own checks.
pub const NAME_STATEMENT: TaskSpec = TaskSpec {
    id: "name_statement",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/name_statement.schema.json"),
    max_tokens: 120,
    temperature: 0.0,
};

/// Say what a plan result means in plain English, from a few facts only (success rate, ages,
/// whether money runs out). The caller refuses any number the facts do not contain.
pub const EXPLAIN: TaskSpec = TaskSpec {
    id: "explain",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/explain.schema.json"),
    max_tokens: 300,
    temperature: 0.2,
};

/// Suggest which existing option of each assumption suits a household, with a short reason. The
/// caller keeps only real options and the person accepts or rejects each one.
pub const SUGGEST_ASSUMPTIONS: TaskSpec = TaskSpec {
    id: "suggest_assumptions",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/suggest_assumptions.schema.json"),
    max_tokens: 500,
    temperature: 0.2,
};

/// Turn a question about the person's money into a closed request (what, which period, which
/// category or account). The app answers it from the ledger itself, so the model never writes
/// an answer and never sees a number.
pub const ASK_ROUTE: TaskSpec = TaskSpec {
    id: "ask_route",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/ask_route.schema.json"),
    max_tokens: 120,
    temperature: 0.0,
};

/// Guess what something the person owns would sell for today, as a low, likely and high dollar
/// figure with a short basis. The app labels it an estimate and the person confirms the value.
pub const ESTIMATE_VALUE: TaskSpec = TaskSpec {
    id: "estimate_value",
    version: 1,
    prompt: "{{input}}",
    schema: include_str!("../prompts/estimate_value.schema.json"),
    max_tokens: 200,
    temperature: 0.0,
};

/// Every task, so a completer can find one by the name the app asks for.
pub const ALL: &[&TaskSpec] = &[
    &WHATIF,
    &CATEGORIZE,
    &NAME_STATEMENT,
    &EXPLAIN,
    &SUGGEST_ASSUMPTIONS,
    &ASK_ROUTE,
    &ESTIMATE_VALUE,
];

pub fn by_id(id: &str) -> Option<&'static TaskSpec> {
    ALL.iter().copied().find(|t| t.id == id)
}

#[cfg(test)]
mod tests;
