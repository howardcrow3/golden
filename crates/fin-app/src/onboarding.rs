//! Staged setup: "Set up Golden" in three stages, each built on the data imported before it.
//!
//! The stages: add your accounts (import is the foundation), tidy what came in, your household.
//!
//! Each stage lists a few sections. A section is `found` when Golden sees it in the data, or the
//! person answers it: `none` ("I don't have any"), `later` ("Do it later", listed under Left for
//! later) or `done`. A stage can be finished once no section is still `open`; finishing it opens
//! more of the sidebar and shows a reveal. Kept in one local setting, never synced to a partner.
use crate::balance::is_debt_kind;
use crate::{is_investment_kind, App};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "onboarding";
/// The stage number once setup is finished: everything is open.
pub const DONE: u8 = 4;
/// Answers a person can give a section.
pub const ANSWERS: [&str; 3] = ["none", "later", "done"];

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct Saved {
    stage: u8,
    #[serde(default)]
    answers: BTreeMap<String, String>,
    /** Whose pay each paycheck is, by payee, from the pay step; the household step starts from these names. */
    #[serde(default)]
    pay_names: BTreeMap<String, String>,
    /** The person said they're done with setup: Set up Golden leaves the sidebar. */
    #[serde(default)]
    hidden: bool,
    /** Pay added in the pay step from paystubs, by hand, or picked from the deposits. */
    #[serde(default)]
    pay_sources: Vec<PaySource>,
}

#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub key: &'static str,
    pub stage: u8,
    pub title: &'static str,
    /// One line on what it covers, or what Golden found.
    pub detail: String,
    /// found, open, none, later or done.
    pub status: String,
    /// Golden saw it in the data (an answer can still sit on top).
    pub found: bool,
    /// The screen that does it, by its sidebar name (or "Settings > Family").
    pub page: &'static str,
    /// The button that opens that screen.
    pub action: &'static str,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub n: u8,
    pub title: &'static str,
    pub blurb: &'static str,
    pub sections: Vec<Section>,
    pub can_finish: bool,
    /// Why it can't be finished yet, in a sentence (for the disabled button's title).
    pub why_not: Option<String>,
}

/// Pay the person added in the pay step: from a paystub, by hand, or picked from the money that
/// came in. Amounts are per paycheck.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaySource {
    /// Empty when adding; Golden gives it one.
    #[serde(default)]
    pub id: String,
    /// The employer or what the pay is ("Acme salary").
    pub label: String,
    /// Whose pay it is, when known.
    #[serde(default)]
    pub whose: String,
    /// weekly, biweekly, semimonthly, monthly, yearly, or "irregular".
    pub cadence: String,
    /// Take-home per paycheck (for irregular pay: per month).
    pub net_cents: i64,
    /// Before tax per paycheck, when a paystub says.
    #[serde(default)]
    pub gross_cents: i64,
    /// Put into a 401(k) or similar per paycheck, when a paystub says.
    #[serde(default)]
    pub retirement_cents: i64,
    /// "paystub", "hand" or "deposits".
    pub source: String,
    /// The paystub in Documents.
    #[serde(default)]
    pub document_id: Option<i64>,
    #[serde(default)]
    pub pay_date: Option<String>,
    /// The paycheck split into Golden's categories (Gross pay, taxes, 401(k)...), from a
    /// paystub. They add up to net pay.
    #[serde(default)]
    pub lines: Vec<crate::paystub::PayLine>,
}

/// Paychecks a year for a cadence (irregular pay is counted per month).
pub fn per_year(cadence: &str) -> i64 {
    match cadence {
        "weekly" => 52,
        "biweekly" | "every two weeks" => 26,
        "semimonthly" | "twice a month" => 24,
        "monthly" | "irregular" => 12,
        "quarterly" => 4,
        "yearly" => 1,
        _ => 0,
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Onboarding {
    /// The stage being worked on, 1 to 3, or 4 once setup is finished.
    pub stage: u8,
    pub stages: Vec<Stage>,
    /// Sections answered "Do it later", in stage order, so there's always a way back.
    pub later: Vec<Section>,
    /// Whose pay each paycheck is, by payee (named in the pay step).
    pub pay_names: BTreeMap<String, String>,
    /// Pay added in the pay step.
    pub pay_sources: Vec<PaySource>,
    /// Whether Set up Golden stays in the sidebar: until setup is finished with nothing left to
    /// answer, or the person says they're done with it.
    pub in_sidebar: bool,
}

impl App {
    fn onboarding_saved(&self) -> Result<Saved, String> {
        if let Some(raw) = self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            if let Ok(s) = serde_json::from_str::<Saved>(&raw) {
                return Ok(s);
            }
        }
        // First look: someone who already has accounts set Golden up before stages existed,
        // so nothing gets locked away from them. A new install starts at stage 1.
        let stage = if self.accounts()?.is_empty() { 1 } else { DONE };
        let s = Saved {
            stage,
            ..Saved::default()
        };
        self.onboarding_store(&s)?;
        Ok(s)
    }

    fn onboarding_store(&self, s: &Saved) -> Result<(), String> {
        let raw = serde_json::to_string(s).map_err(|e| e.to_string())?;
        self.db.set_setting(KEY, &raw).map_err(|e| e.to_string())
    }

    /// Where setup stands: the stage, each stage's sections and what's left for later.
    pub fn onboarding(&self) -> Result<Onboarding, String> {
        let _ = self.file_mortgages_once();
        let saved = self.onboarding_saved()?;
        let accounts = self.accounts()?;
        let count = |f: &dyn Fn(&str) -> bool| accounts.iter().filter(|a| f(&a.kind)).count();
        let cash = count(&|k| !is_debt_kind(k) && !is_investment_kind(k));
        let cards = count(&|k| {
            k.to_ascii_lowercase().contains("credit") || k.to_ascii_lowercase().contains("card")
        });
        let invest = count(&|k| is_investment_kind(k));
        let loans = count(&|k| {
            let k = k.to_ascii_lowercase();
            is_debt_kind(&k) && !k.contains("credit") && !k.contains("card")
        });
        let today = (self.clock)();
        let from = today - chrono::Duration::days(365);
        let recurring = if accounts.is_empty() {
            Vec::new()
        } else {
            self.recurring(&from.to_string(), &today.to_string())?
        };
        let pay = recurring.iter().filter(|r| r.is_pay()).count() + saved.pay_sources.len();
        let bills = recurring.iter().filter(|r| r.typical_cents < 0).count();
        let has_txns = self.db.txn_count().map_err(|e| e.to_string())? > 0;
        let uncategorized = if has_txns {
            self.db
                .uncategorized_txns()
                .map_err(|e| e.to_string())?
                .len()
        } else {
            0
        };
        let household = self.household_is_saved()?;
        let home = household && self.household()?.home.is_some();
        let mortgage = accounts
            .iter()
            .any(|a| a.kind.to_ascii_lowercase().contains("mortgage"));

        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let sec = |key, stage, title, found: bool, detail: String, page, action| Section {
            key,
            stage,
            title,
            detail,
            status: String::new(),
            found,
            page,
            action,
        };
        let mut all = vec![
            sec("banks", 1, "Bank accounts and cards", cash + cards > 0,
                if cash + cards > 0 { format!("Found {}", plural(cash + cards, "account", "accounts")) } else { "Checking, savings and credit cards. Connect a bank or drop in statements.".into() },
                "Documents", "Add statements"),
            sec("investments", 1, "Investments and retirement", invest > 0,
                if invest > 0 { format!("Found {}", plural(invest, "account", "accounts")) } else { "Brokerage, 401(k), IRA and HSA statements.".into() },
                "Documents", "Add statements"),
            sec("loans", 1, "Loans and mortgage", loans > 0,
                if loans > 0 { format!("Found {}", plural(loans, "loan", "loans")) } else { "Mortgage, car and student loan statements.".into() },
                "Documents", "Add statements"),
            sec("pay", 2, "Pay", pay > 0,
                if pay > 0 { format!("Found {}. Check whose pay each one is.", plural(pay, "paycheck", "paychecks")) } else { "Paychecks and other money that comes in on a schedule.".into() },
                "Recurring", "Check pay"),
            sec("spending", 2, "Bills and spending", bills > 0 || (has_txns && uncategorized == 0),
                if !has_txns { "Bills, subscriptions, groceries, dining and the rest.".into() }
                else if uncategorized == 0 { format!("{} found, and every transaction has a category", plural(bills, "bill", "bills")) }
                else { format!("{} found. {} still need a category", plural(bills, "bill", "bills"), plural(uncategorized, "transaction", "transactions")) },
                "Transactions", "Check spending"),
            sec("transfers", 2, "Transfers and savings", false,
                "Money moved to savings, investments and card payments, so it doesn't count as spending.".into(),
                "Transactions", "Check transfers"),
            sec("household", 3, "Who is in your household", household,
                if household { "Saved".into() } else { "Ages, children, how you file taxes and where you live.".into() },
                "Settings > Family", "Add your household"),
            sec("home", 3, "Your home", home,
                if home { "Saved with what it's worth".into() } else if mortgage { "Golden found a mortgage. Add what the home is worth.".into() } else { "What it's worth and what's owed, or that you rent.".into() },
                "Loans", "Add your home"),
        ];
        for s in &mut all {
            s.status = match saved.answers.get(s.key) {
                Some(a) => a.clone(),
                None if s.found => "found".into(),
                None => "open".into(),
            };
        }
        let titles = [
            (
                "Add your accounts",
                "Bring in statements or connect your banks. Everything else builds on this.",
            ),
            (
                "Tidy what came in",
                "Check what Golden found: pay, bills and spending, and transfers.",
            ),
            (
                "Your household",
                "Who's in it and the home, so the plan fits you.",
            ),
        ];
        let stages: Vec<Stage> = (1..=3u8)
            .map(|n| {
                let sections: Vec<Section> = all.iter().filter(|s| s.stage == n).cloned().collect();
                let open: Vec<&str> = sections
                    .iter()
                    .filter(|s| s.status == "open")
                    .map(|s| s.title)
                    .collect();
                let why_not = if n == 1 && accounts.is_empty() {
                    Some(
                        "Add at least one account first: everything else is built from it."
                            .to_string(),
                    )
                } else if !open.is_empty() {
                    Some(format!(
                        "Answer {} first, or choose I don't have any or Do it later.",
                        open.join(", ")
                    ))
                } else {
                    None
                };
                let (title, blurb) = titles[(n - 1) as usize];
                Stage {
                    n,
                    title,
                    blurb,
                    can_finish: why_not.is_none(),
                    why_not,
                    sections,
                }
            })
            .collect();
        let later = all.into_iter().filter(|s| s.status == "later").collect();
        let open_left = stages
            .iter()
            .flat_map(|s| &s.sections)
            .any(|s| s.status == "open");
        let in_sidebar = !saved.hidden && (saved.stage < DONE || open_left);
        Ok(Onboarding {
            stage: saved.stage,
            stages,
            later,
            pay_names: saved.pay_names,
            pay_sources: saved.pay_sources,
            in_sidebar,
        })
    }

    /// Answer a section: "none", "later" or "done". None takes the answer back.
    pub fn set_onboarding_answer(
        &self,
        key: &str,
        answer: Option<&str>,
    ) -> Result<Onboarding, String> {
        let known = self
            .onboarding()?
            .stages
            .iter()
            .flat_map(|s| s.sections.iter())
            .any(|s| s.key == key);
        if !known {
            return Err(format!("There's no setup section called {key}."));
        }
        let mut saved = self.onboarding_saved()?;
        match answer {
            Some(a) if ANSWERS.contains(&a) => {
                saved.answers.insert(key.to_string(), a.to_string());
            }
            Some(a) => return Err(format!("{a} isn't an answer: use none, later or done.")),
            None => {
                saved.answers.remove(key);
            }
        }
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// Finish the current stage, opening the next one (stage 3 finishes setup).
    pub fn finish_onboarding_stage(&self, stage: u8) -> Result<Onboarding, String> {
        let now = self.onboarding()?;
        if stage != now.stage {
            return Err(format!("Stage {stage} isn't the one being set up."));
        }
        let st = &now.stages[(stage - 1) as usize];
        if let Some(why) = &st.why_not {
            return Err(why.clone());
        }
        let mut saved = self.onboarding_saved()?;
        saved.stage = stage + 1;
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// Say whose pay a paycheck is (by its payee); an empty or missing name forgets it.
    pub fn set_onboarding_pay_name(
        &self,
        payee: &str,
        name: Option<&str>,
    ) -> Result<Onboarding, String> {
        let mut saved = self.onboarding_saved()?;
        match name.map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => {
                saved.pay_names.insert(payee.to_string(), n.to_string());
            }
            None => {
                saved.pay_names.remove(payee);
            }
        }
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// Skip the stages and open everything now. Answers are kept.
    pub fn skip_onboarding(&self) -> Result<Onboarding, String> {
        let mut saved = self.onboarding_saved()?;
        saved.stage = DONE;
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// "I'm done with setup" (true) takes Set up Golden out of the sidebar and opens every screen;
    /// false brings it back (from Settings). Answers are kept either way.
    pub fn hide_onboarding(&self, hidden: bool) -> Result<Onboarding, String> {
        let mut saved = self.onboarding_saved()?;
        saved.hidden = hidden;
        if hidden {
            saved.stage = DONE;
        }
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// Go back from the first step of a stage to the stage before (its screens stay as they were).
    pub fn back_onboarding_stage(&self, stage: u8) -> Result<Onboarding, String> {
        let mut saved = self.onboarding_saved()?;
        if stage != saved.stage || !(2..DONE).contains(&stage) {
            return Err(format!("Stage {stage} isn't the one being set up."));
        }
        saved.stage = stage - 1;
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// Add pay in the pay step, or change one added before (same id).
    pub fn save_pay_source(&self, mut p: PaySource) -> Result<Onboarding, String> {
        self.require_edit()?;
        p.label = p.label.trim().to_string();
        p.whose = p.whose.trim().to_string();
        if p.label.is_empty() {
            return Err("Name the pay: the employer, or what it's for.".into());
        }
        if p.net_cents <= 0 {
            return Err("Type what lands in your account each time.".into());
        }
        if per_year(&p.cadence) == 0 {
            return Err("Choose how often it's paid.".into());
        }
        let mut saved = self.onboarding_saved()?;
        if p.id.is_empty() {
            let n = saved.pay_sources.len() + 1;
            let mut id = format!("pay{n}");
            let mut k = n;
            while saved.pay_sources.iter().any(|x| x.id == id) {
                k += 1;
                id = format!("pay{k}");
            }
            p.id = id;
            saved.pay_sources.push(p);
        } else {
            match saved.pay_sources.iter_mut().find(|x| x.id == p.id) {
                Some(x) => *x = p,
                None => return Err("That pay isn't in setup any more.".into()),
            }
        }
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    pub fn remove_pay_source(&self, id: &str) -> Result<Onboarding, String> {
        self.require_edit()?;
        let mut saved = self.onboarding_saved()?;
        saved.pay_sources.retain(|x| x.id != id);
        self.onboarding_store(&saved)?;
        self.onboarding()
    }

    /// A paystub (PDF, scan or photo) added in the pay step: filed in Documents under Paystubs,
    /// read for employer, pay, tax and 401(k), and added as pay.
    pub fn add_paystub(&mut self, name: &str, bytes: &[u8]) -> Result<Onboarding, String> {
        self.require_edit()?;
        let text = self.read(bytes)?.body;
        let stub = self.read_paystub(&text).map_err(|e| {
            format!("{name}: {e} Add the pay by hand instead, or try a clearer copy.")
        })?;
        let filed = self.file_document(name, bytes)?;
        let cadence = match stub.frequency.as_str() {
            "" => "biweekly".to_string(),
            f => f.to_string(),
        };
        let label = if stub.employer.trim().is_empty() {
            "Pay".to_string()
        } else {
            stub.employer.trim().to_string()
        };
        let saved = self.onboarding_saved()?;
        // The same employer's newer stub takes the place of the older one.
        let existing = saved
            .pay_sources
            .iter()
            .find(|x| x.source == "paystub" && x.label.eq_ignore_ascii_case(&label))
            .cloned();
        if let Some(old) = &existing {
            if old.pay_date.is_some() && stub.pay_date.is_some() && old.pay_date > stub.pay_date {
                return self.onboarding();
            }
        }
        let p = PaySource {
            id: existing.as_ref().map(|x| x.id.clone()).unwrap_or_default(),
            label,
            whose: existing.map(|x| x.whose).unwrap_or_default(),
            cadence,
            net_cents: stub.net_cents,
            gross_cents: stub.gross_cents,
            retirement_cents: stub.retirement_cents,
            source: "paystub".into(),
            document_id: filed.document_id,
            pay_date: stub.pay_date,
            lines: stub.lines,
        };
        self.save_pay_source(p)
    }
}
