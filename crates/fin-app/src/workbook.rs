//! The household workbook: one formatted Excel file with everything a partner or accountant
//! needs to read — accounts, every transaction, spending by category, the mine/yours/ours
//! split, budgets, the retirement plan and its scenarios.
//!
//! It is a read-only copy: nothing typed into the file comes back into Golden. Like every
//! other export it works in every licence state and is written only where the person chooses.
use crate::owners::{OwnerChoice, Owners};
use crate::scenarios::Plan;
use crate::xlsx::{sum, workbook, Cell, Sheet};
use crate::App;
use chrono::NaiveDate;
use fin_db::sides::Side;
use fin_plan::quickplan::{self, QuickPlanResult};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// How many simulated futures each plan column runs. Enough for a steady success rate while
/// keeping the export quick with several scenarios.
pub const WORKBOOK_RUNS: usize = 1000;

/// What a line does to cash flow, matching the app's own totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counts {
    Income,
    Spending,
    /// Money moved between the household's own accounts.
    Transfer,
    /// Netted against another line (a matched transfer, duplicate or cancelled pair).
    Matched,
}

impl Counts {
    fn label(self) -> &'static str {
        match self {
            Counts::Income => "Income",
            Counts::Spending => "Spending",
            Counts::Transfer => "Transfer",
            Counts::Matched => "Matched",
        }
    }

    fn of(cents: i64, category: &str, netted: bool, refund: bool) -> Counts {
        if netted {
            Counts::Matched
        } else if category == "Transfer" {
            Counts::Transfer
        } else if cents < 0 || refund {
            Counts::Spending
        } else {
            Counts::Income
        }
    }
}

/// One exported row: a whole line, or one part of a split line.
#[derive(Debug, Clone)]
struct Line {
    day: NaiveDate,
    account: String,
    payee: String,
    memo: String,
    category: String,
    cents: i64,
    owner: usize,
    side: Option<Side>,
    tags: String,
    note: String,
    split: String,
    counts: Counts,
}

/// Everything read from the database for the workbook, so the slow plan runs can happen
/// without holding the app.
pub struct WorkbookPrep {
    today: NaiveDate,
    from: NaiveDate,
    to: NaiveDate,
    business: bool,
    owners: Vec<OwnerChoice>,
    accounts: Vec<AccountLine>,
    lines: Vec<Line>,
    budgets: Vec<crate::budget::BudgetRow>,
    monthly: BTreeMap<String, i64>,
    household: crate::household::Household,
    assumptions: Vec<crate::household::AssumptionRow>,
    plans: Vec<(String, Vec<String>, Plan)>,
    skipped: Vec<String>,
}

struct AccountLine {
    name: String,
    kind: String,
    institution: String,
    owner: usize,
    side: String,
    cents: i64,
}

impl App {
    /// Read what the household workbook needs for transactions between `from` and `to`.
    pub fn prepare_workbook(&self, from: &str, to: &str) -> Result<WorkbookPrep, String> {
        let from_d = crate::parse_day(from)?;
        let to_d = crate::parse_day(to)?;
        if from_d > to_d {
            return Err("The start date is after the end date.".into());
        }
        let today = (self.clock)();
        let business = self.business_enabled();
        let owners = self.owner_choices()?;
        let who = self.owners()?;
        let index = |o: &fin_db::owners::Owner| {
            owners
                .iter()
                .position(|c| c.id == o.as_str())
                .unwrap_or(owners.len() - 1)
        };
        let institutions = self.db.account_institutions().map_err(|e| e.to_string())?;
        let rows = self.accounts()?;
        let names: HashMap<i64, String> = rows.iter().map(|a| (a.id, a.name.clone())).collect();
        let mut accounts: Vec<AccountLine> = rows
            .iter()
            .map(|a| AccountLine {
                name: a.name.clone(),
                kind: a.kind.clone(),
                institution: institutions.get(&a.id).cloned().unwrap_or_default(),
                owner: index(&who.account(a.id)),
                side: a.side.clone(),
                cents: a.balance_cents,
            })
            .collect();
        accounts.sort_by(|a, b| a.owner.cmp(&b.owner).then(a.name.cmp(&b.name)));

        let lines = self.workbook_lines(from_d, to_d, &who, &names, &index)?;
        let month = to_d.format("%Y-%m-%d").to_string();
        let budgets = self.budget_status(&month, "month")?;
        let monthly = self.budgets()?.monthly;
        let household = self.household()?;
        let assumptions = self.assumptions()?;
        let (plans, skipped) = match self.all_plans(today) {
            Ok(p) => p,
            Err(e) => (vec![], vec![format!("The plan can't run yet: {e}")]),
        };
        Ok(WorkbookPrep {
            today,
            from: from_d,
            to: to_d,
            business,
            owners,
            accounts,
            lines,
            budgets,
            monthly,
            household,
            assumptions,
            plans,
            skipped,
        })
    }

    fn workbook_lines(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        who: &Owners,
        names: &HashMap<i64, String>,
        index: &dyn Fn(&fin_db::owners::Owner) -> usize,
    ) -> Result<Vec<Line>, String> {
        let account_sides = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand_sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let splits = self.db.all_sided_splits().map_err(|e| e.to_string())?;
        let extras = self.db.txn_extras().map_err(|e| e.to_string())?;
        let flags = self.db.txn_flags().map_err(|e| e.to_string())?;
        let mut txns = self.db.txns_between(from, to).map_err(|e| e.to_string())?;
        txns.sort_by(|a, b| a.day.cmp(&b.day).then(a.id.cmp(&b.id)));
        let mut out = vec![];
        for t in txns {
            let acct = t.account.0;
            let line_side = hand_sides
                .get(&t.id)
                .or_else(|| account_sides.get(&acct))
                .copied()
                .unwrap_or(Side::Personal);
            let (note, tags) = extras.get(&t.id).cloned().unwrap_or_default();
            let (netted, refund) = flags.get(&t.id).copied().unwrap_or((false, false));
            let base = Line {
                day: t.day,
                account: names.get(&acct).cloned().unwrap_or_default(),
                payee: t.payee.clone(),
                memo: t.memo.clone(),
                category: t.category.clone().unwrap_or_default(),
                cents: t.amount.cents(),
                owner: index(&who.line(t.id, acct)),
                side: Some(line_side),
                tags: tags
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
                note,
                split: String::new(),
                counts: Counts::Income,
            };
            match splits.get(&t.id) {
                Some(parts) if !parts.is_empty() => {
                    let n = parts.len();
                    for (i, (category, cents, side)) in parts.iter().enumerate() {
                        out.push(Line {
                            category: category.clone(),
                            cents: *cents,
                            owner: index(&who.part(t.id, acct, i)),
                            side: Some(side.unwrap_or(line_side)),
                            split: format!("Part {} of {n}", i + 1),
                            counts: Counts::of(*cents, category, netted, refund),
                            ..base.clone()
                        });
                    }
                }
                _ => {
                    let counts = Counts::of(base.cents, &base.category, netted, refund);
                    out.push(Line { counts, ..base });
                }
            }
        }
        Ok(out)
    }

    /// Build the workbook and write it to `path` (the file the person picked). An existing
    /// file there is replaced, as a Save dialog has already asked about that.
    pub fn save_workbook(prep: WorkbookPrep, path: &Path) -> Result<PathBuf, String> {
        let bytes = prep.build(WORKBOOK_RUNS)?;
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // Add ".xlsx" rather than replace what follows the last dot: "Taxes 2026.v2" must not
        // become (and overwrite) "Taxes 2026.xlsx".
        let path = if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
        {
            path.to_path_buf()
        } else {
            let mut name = path.as_os_str().to_os_string();
            name.push(".xlsx");
            PathBuf::from(name)
        };
        std::fs::write(&path, bytes).map_err(|e| format!("Couldn't save the workbook: {e}"))?;
        Ok(path)
    }
}

/// The default file name for a workbook exported on `today`.
pub fn workbook_file_name(today: NaiveDate) -> String {
    format!("golden-household-{}.xlsx", today.format("%Y-%m-%d"))
}

fn text(s: impl Into<String>) -> Cell {
    Cell::Text(s.into())
}

fn bold(s: impl Into<String>) -> Cell {
    Cell::Bold(s.into())
}

fn side_label(s: Option<Side>) -> &'static str {
    match s {
        Some(Side::Business) => "Business",
        _ => "Personal",
    }
}

impl WorkbookPrep {
    /// Run the plans and lay out every sheet. `runs` is the number of simulated futures.
    pub fn build(self, runs: usize) -> Result<Vec<u8>, String> {
        let mut results: Vec<(String, Vec<String>, QuickPlanResult)> = vec![];
        let mut skipped = self.skipped.clone();
        for (name, descriptions, (plan, picks)) in &self.plans {
            match quickplan::run_plan(plan, picks, runs) {
                Ok(r) => results.push((name.clone(), descriptions.clone(), r)),
                Err(e) => skipped.push(format!("{name}: {e}")),
            }
        }
        let sheets = vec![
            self.summary_sheet(results.first().map(|r| &r.2)),
            self.accounts_sheet(),
            self.transactions_sheet(),
            self.category_sheet(),
            self.split_sheet(),
            self.budget_sheet(),
            self.plan_sheet(results.first().map(|r| &r.2)),
            self.projection_sheet(results.first().map(|r| &r.2)),
            self.scenario_sheet(&results, &skipped),
        ];
        Ok(workbook(&sheets))
    }

    fn range_note(&self) -> String {
        format!(
            "Transactions from {} to {} · exported {} · a read-only copy: changes made here don't go back into Golden.",
            self.from.format("%Y-%m-%d"),
            self.to.format("%Y-%m-%d"),
            self.today.format("%Y-%m-%d"),
        )
    }

    /// Per owner (people, then joint): income, spending (as a positive amount), what they
    /// hold and owe, and spending by category.
    pub(crate) fn owner_split(&self) -> Vec<crate::mine_yours::OwnerSplit> {
        (0..self.owners.len())
            .map(|o| {
                let mut by_category: BTreeMap<String, i64> = BTreeMap::new();
                for l in self
                    .lines
                    .iter()
                    .filter(|l| l.owner == o && l.counts == Counts::Spending)
                {
                    let name = if l.category.is_empty() {
                        "Uncategorized"
                    } else {
                        l.category.as_str()
                    };
                    *by_category.entry(name.to_string()).or_default() -= l.cents;
                }
                by_category.retain(|_, v| *v != 0);
                crate::mine_yours::OwnerSplit {
                    id: self.owners[o].id.clone(),
                    label: self.owners[o].label.clone(),
                    income_cents: self.counted(Some(o), Counts::Income),
                    spending_cents: -self.counted(Some(o), Counts::Spending),
                    holds_cents: self
                        .accounts
                        .iter()
                        .filter(|a| a.owner == o)
                        .map(|a| a.cents.max(0))
                        .sum(),
                    owes_cents: -self
                        .accounts
                        .iter()
                        .filter(|a| a.owner == o)
                        .map(|a| a.cents.min(0))
                        .sum::<i64>(),
                    by_category,
                }
            })
            .collect()
    }

    pub(crate) fn range(&self) -> (NaiveDate, NaiveDate) {
        (self.from, self.to)
    }

    fn counted(&self, owner: Option<usize>, counts: Counts) -> i64 {
        self.lines
            .iter()
            .filter(|l| l.counts == counts && owner.is_none_or(|o| l.owner == o))
            .map(|l| l.cents)
            .sum()
    }

    fn summary_sheet(&self, plan: Option<&QuickPlanResult>) -> Sheet {
        let assets: i64 = self.accounts.iter().map(|a| a.cents.max(0)).sum();
        let debts: i64 = self.accounts.iter().map(|a| (-a.cents).max(0)).sum();
        let income = self.counted(None, Counts::Income);
        let spending = -self.counted(None, Counts::Spending);
        let mut rows = vec![
            vec![Cell::Title("Golden household workbook".into())],
            vec![Cell::Note(self.range_note())],
            vec![],
            vec![text("What"), text("Amount")],
            vec![text("Net worth"), Cell::Money(assets - debts)],
            vec![text("What you hold"), Cell::Money(assets)],
            vec![text("What you owe"), Cell::Money(-debts)],
            vec![text("Income in this period"), Cell::Money(income)],
            vec![text("Spending in this period"), Cell::Money(-spending)],
            vec![text("Net in this period"), Cell::Money(income - spending)],
        ];
        if let Some(p) = plan {
            rows.push(vec![]);
            rows.push(vec![bold("Retirement plan")]);
            rows.push(vec![
                text("Chance the money lasts"),
                Cell::Percent(p.success_rate),
            ]);
            rows.push(vec![
                text("Median left at the end"),
                Cell::Money(p.p50_cents),
            ]);
            if let Some(y) = p.depleted_year {
                rows.push(vec![
                    text("Typical year the money runs out"),
                    Cell::Number(y as f64),
                ]);
            }
        }
        rows.push(vec![]);
        rows.push(vec![bold("Sheets in this workbook")]);
        for (name, what) in [
            ("Accounts", "Every account with its owner and balance."),
            (
                "Transactions",
                "Every line in the period; split lines show one row per part.",
            ),
            (
                "By category",
                "Income and spending by category, split by owner.",
            ),
            (
                "Mine Yours Ours",
                "Each person's and the joint share of income, spending and net worth.",
            ),
            ("Budgets", "Monthly budgets against this month's spending."),
            (
                "Plan",
                "The retirement plan's inputs and its year-by-year projection.",
            ),
            ("Scenarios", "The current plan beside each saved scenario."),
        ] {
            rows.push(vec![text(name), Cell::Note(what.into())]);
        }
        Sheet::new("Summary", rows)
            .header_at(3)
            .with_widths(vec![34.0, 18.0])
    }

    fn accounts_sheet(&self) -> Sheet {
        let mut head = vec![
            text("Account"),
            text("Type"),
            text("Institution"),
            text("Owner"),
        ];
        if self.business {
            head.push(text("Side"));
        }
        head.push(text("Balance"));
        let money_col = head.len() - 1;
        let mut rows = vec![
            vec![Cell::Title("Accounts".into())],
            vec![Cell::Note(format!(
                "Balances as of {}. Money owed shows as a negative balance.",
                self.today.format("%Y-%m-%d")
            ))],
            head,
        ];
        let first = rows.len();
        for a in &self.accounts {
            let mut r = vec![
                text(&a.name),
                text(&a.kind),
                text(&a.institution),
                text(&self.owners[a.owner].label),
            ];
            if self.business {
                r.push(text(if a.side == "business" {
                    "Business"
                } else {
                    "Personal"
                }));
            }
            r.push(Cell::Money(a.cents));
            rows.push(r);
        }
        let last = rows.len() - 1;
        let mut total = vec![Cell::TotalLabel("Net worth".into())];
        total.resize(money_col, Cell::Empty);
        total.push(Cell::Total {
            formula: sum(money_col, first, last),
            cents: self.accounts.iter().map(|a| a.cents).sum(),
        });
        rows.push(total);
        Sheet::new("Accounts", rows).header_at(2).with_filter()
    }

    fn transactions_sheet(&self) -> Sheet {
        let mut head = vec![
            text("Date"),
            text("Account"),
            text("Payee"),
            text("Category"),
            text("Amount"),
            text("Owner"),
            text("Counts as"),
        ];
        if self.business {
            head.push(text("Side"));
        }
        for h in ["Split", "Tags", "Note", "Memo"] {
            head.push(text(h));
        }
        let mut rows = vec![
            vec![Cell::Title("Transactions".into())],
            vec![Cell::Note(self.range_note())],
            head,
        ];
        let first = rows.len();
        for l in &self.lines {
            let mut r = vec![
                Cell::Date(l.day),
                text(&l.account),
                text(&l.payee),
                text(if l.category.is_empty() {
                    "Uncategorized"
                } else {
                    &l.category
                }),
                Cell::Money(l.cents),
                text(&self.owners[l.owner].label),
                text(l.counts.label()),
            ];
            if self.business {
                r.push(text(side_label(l.side)));
            }
            r.push(text(&l.split));
            r.push(text(&l.tags));
            r.push(text(&l.note));
            r.push(text(&l.memo));
            rows.push(r);
        }
        let last = rows.len() - 1;
        rows.push(vec![
            Cell::TotalLabel("Total".into()),
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Total {
                formula: sum(4, first, last),
                cents: self.lines.iter().map(|l| l.cents).sum(),
            },
        ]);
        let mut widths = vec![12.0, 20.0, 32.0, 20.0, 14.0, 14.0, 11.0];
        if self.business {
            widths.push(10.0);
        }
        widths.extend([12.0, 18.0, 30.0, 30.0]);
        Sheet::new("Transactions", rows)
            .header_at(2)
            .with_filter()
            .with_widths(widths)
    }

    fn category_sheet(&self) -> Sheet {
        // Category -> amount per owner, for income and spending separately.
        let n = self.owners.len();
        let mut income: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut spending: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        for l in &self.lines {
            let cat = if l.category.is_empty() {
                "Uncategorized".to_string()
            } else {
                l.category.clone()
            };
            match l.counts {
                Counts::Income => {
                    income.entry(cat).or_insert_with(|| vec![0; n])[l.owner] += l.cents
                }
                Counts::Spending => {
                    spending.entry(cat).or_insert_with(|| vec![0; n])[l.owner] -= l.cents
                }
                _ => {}
            }
        }
        let mut head = vec![text("Category")];
        head.extend(self.owners.iter().map(|o| text(&o.label)));
        head.push(text("Total"));
        let mut rows = vec![
            vec![Cell::Title("By category".into())],
            vec![Cell::Note(format!(
                "{} Transfers between your own accounts and matched lines are left out, as in Golden's own totals.",
                self.range_note()
            ))],
            head,
        ];
        let block = |rows: &mut Vec<Vec<Cell>>, title: &str, map: BTreeMap<String, Vec<i64>>| {
            let mut list: Vec<(String, Vec<i64>)> = map.into_iter().collect();
            list.sort_by(|a, b| {
                b.1.iter()
                    .sum::<i64>()
                    .cmp(&a.1.iter().sum::<i64>())
                    .then(a.0.cmp(&b.0))
            });
            rows.push(vec![bold(title)]);
            let first = rows.len();
            for (cat, per) in &list {
                let r = rows.len();
                let mut row = vec![text(cat)];
                row.extend(per.iter().map(|c| Cell::Money(*c)));
                // The row total is a live formula over the owner columns.
                row.push(Cell::Formula {
                    formula: format!(
                        "SUM({}{}:{}{})",
                        crate::xlsx::column(1),
                        r + 1,
                        crate::xlsx::column(n),
                        r + 1
                    ),
                    cents: per.iter().sum(),
                });
                rows.push(row);
            }
            let last = rows.len() - 1;
            let mut total = vec![Cell::TotalLabel(format!("Total {}", title.to_lowercase()))];
            for c in 0..=n {
                total.push(Cell::Total {
                    formula: sum(c + 1, first, last),
                    cents: if c < n {
                        list.iter().map(|(_, p)| p[c]).sum()
                    } else {
                        list.iter().map(|(_, p)| p.iter().sum::<i64>()).sum()
                    },
                });
            }
            rows.push(total);
            rows.push(vec![]);
        };
        block(&mut rows, "Income", income);
        block(&mut rows, "Spending", spending);
        Sheet::new("By category", rows).header_at(2)
    }

    fn split_sheet(&self) -> Sheet {
        let n = self.owners.len();
        let mut rows = vec![
            vec![Cell::Title("Mine, yours and ours".into())],
            vec![Cell::Note(format!(
                "{} Each line counts once, for its owner, so the rows add up to the household.",
                self.range_note()
            ))],
            vec![
                text("Owner"),
                text("Income"),
                text("Spending"),
                text("Net"),
                text("Holds"),
                text("Owes"),
                text("Net worth"),
            ],
        ];
        let first = rows.len();
        for o in 0..n {
            let income = self.counted(Some(o), Counts::Income);
            let spending = self.counted(Some(o), Counts::Spending);
            let holds: i64 = self
                .accounts
                .iter()
                .filter(|a| a.owner == o)
                .map(|a| a.cents.max(0))
                .sum();
            let owes: i64 = self
                .accounts
                .iter()
                .filter(|a| a.owner == o)
                .map(|a| a.cents.min(0))
                .sum();
            let r = rows.len() + 1;
            rows.push(vec![
                text(&self.owners[o].label),
                Cell::Money(income),
                Cell::Money(spending),
                Cell::Formula {
                    formula: format!("B{r}+C{r}"),
                    cents: income + spending,
                },
                Cell::Money(holds),
                Cell::Money(owes),
                Cell::Formula {
                    formula: format!("E{r}+F{r}"),
                    cents: holds + owes,
                },
            ]);
        }
        let last = rows.len() - 1;
        let col_total = |c: usize| -> i64 {
            (0..n)
                .map(|o| match c {
                    1 => self.counted(Some(o), Counts::Income),
                    2 => self.counted(Some(o), Counts::Spending),
                    3 => {
                        self.counted(Some(o), Counts::Income)
                            + self.counted(Some(o), Counts::Spending)
                    }
                    4 => self
                        .accounts
                        .iter()
                        .filter(|a| a.owner == o)
                        .map(|a| a.cents.max(0))
                        .sum(),
                    5 => self
                        .accounts
                        .iter()
                        .filter(|a| a.owner == o)
                        .map(|a| a.cents.min(0))
                        .sum(),
                    _ => self
                        .accounts
                        .iter()
                        .filter(|a| a.owner == o)
                        .map(|a| a.cents)
                        .sum(),
                })
                .sum()
        };
        let mut total = vec![Cell::TotalLabel("Household".into())];
        for c in 1..=6 {
            total.push(Cell::Total {
                formula: sum(c, first, last),
                cents: col_total(c),
            });
        }
        rows.push(total);
        Sheet::new("Mine Yours Ours", rows).header_at(2)
    }

    fn budget_sheet(&self) -> Sheet {
        let mut rows = vec![
            vec![Cell::Title("Budgets".into())],
            vec![Cell::Note(format!(
                "This month ({}) against each monthly budget. Remaining includes money rolled over from earlier months.",
                self.to.format("%B %Y")
            ))],
            vec![
                text("Category"),
                text("Monthly budget"),
                text("Rolls over"),
                text("Rolled in"),
                text("Spent"),
                text("Remaining"),
            ],
        ];
        let first = rows.len();
        let mut seen: Vec<&str> = vec![];
        for b in &self.budgets {
            seen.push(&b.category);
            rows.push(vec![
                text(&b.category),
                Cell::Money(b.budget_cents),
                text(if b.rolls { "Yes" } else { "" }),
                Cell::Money(b.rollover_cents),
                Cell::Money(b.spent_cents),
                Cell::Money(b.remaining_cents),
            ]);
        }
        // Budgets with nothing to report this month still show their amount.
        for (cat, cents) in &self.monthly {
            let shown = if cat == crate::budget::TOTAL {
                "Total"
            } else {
                cat.as_str()
            };
            if !seen.contains(&shown) {
                rows.push(vec![text(shown), Cell::Money(*cents)]);
            }
        }
        if rows.len() == first {
            rows.push(vec![Cell::Note("No budgets set yet.".into())]);
        }
        Sheet::new("Budgets", rows).header_at(2).with_filter()
    }

    fn plan_sheet(&self, plan: Option<&QuickPlanResult>) -> Sheet {
        let h = &self.household;
        let mut rows = vec![
            vec![Cell::Title("Retirement plan".into())],
            vec![Cell::Note(
                "A projection in today's dollars, from many simulated futures. Educational only, not financial advice.".into(),
            )],
            vec![text("Input"), text("Value")],
        ];
        for (i, p) in h.people.iter().enumerate() {
            let name = if p.name.trim().is_empty() {
                format!("Person {}", i + 1)
            } else {
                p.name.clone()
            };
            rows.push(vec![bold(&name)]);
            rows.push(vec![
                text("  Born"),
                match NaiveDate::parse_from_str(&p.birth_date, "%Y-%m-%d") {
                    Ok(d) => Cell::Date(d),
                    Err(_) => text(&p.birth_date),
                },
            ]);
            rows.push(vec![text("  Retires at"), Cell::Int(p.retire_age as i64)]);
            rows.push(vec![
                text("  Social Security a year"),
                Cell::Money(p.ss_annual_cents),
            ]);
        }
        rows.push(vec![
            text("Filing status"),
            text(h.filing.replace('_', " ")),
        ]);
        rows.push(vec![text("State"), text(&h.state)]);
        rows.push(vec![text("Spending a year"), Cell::Money(h.spending_cents)]);
        for s in &h.streams {
            rows.push(vec![
                text(format!("Income: {}", s.label)),
                Cell::Money(s.annual_cents),
            ]);
        }
        rows.push(vec![text("Cash"), Cell::Money(h.cash_cents)]);
        rows.push(vec![
            text("Taxable investments"),
            Cell::Money(h.taxable_cents),
        ]);
        rows.push(vec![
            text("Traditional (pre-tax) retirement"),
            Cell::Money(h.traditional_cents),
        ]);
        rows.push(vec![text("Roth retirement"), Cell::Money(h.roth_cents)]);
        if !self.assumptions.is_empty() {
            rows.push(vec![]);
            rows.push(vec![bold("Assumptions"), bold("In use")]);
            for a in &self.assumptions {
                let picked = a
                    .options
                    .iter()
                    .find(|o| o.label == a.active)
                    .map(|o| format!("{} ({:.0}% likely)", o.label, o.probability * 100.0))
                    .unwrap_or_else(|| a.active.clone());
                rows.push(vec![text(a.key.replace('_', " ")), text(picked)]);
            }
        }
        let Some(p) = plan else {
            rows.push(vec![]);
            rows.push(vec![Cell::Note("The plan couldn't run with the household as it is. Open Retirement in Golden to finish it.".into())]);
            return Sheet::new("Plan", rows)
                .header_at(2)
                .with_widths(vec![34.0, 26.0]);
        };
        rows.push(vec![]);
        rows.push(vec![bold("Results")]);
        rows.push(vec![
            text("Chance the money lasts"),
            Cell::Percent(p.success_rate),
        ]);
        rows.push(vec![
            text("Left at the end, poor markets (10th percentile)"),
            Cell::Money(p.p10_cents),
        ]);
        rows.push(vec![
            text("Left at the end, typical (median)"),
            Cell::Money(p.p50_cents),
        ]);
        rows.push(vec![
            text("Left at the end, strong markets (90th percentile)"),
            Cell::Money(p.p90_cents),
        ]);
        if let Some(y) = p.depleted_year {
            rows.push(vec![
                text("Typical year the money runs out"),
                Cell::Number(y as f64),
            ]);
        }
        rows.push(vec![text("Simulated futures"), Cell::Int(p.runs as i64)]);
        for m in &p.milestones {
            rows.push(vec![
                text(&m.label),
                text(format!("{} (age {})", m.year, m.age)),
            ]);
        }
        for a in &p.alerts {
            rows.push(vec![text("Heads-up"), text(&a.message)]);
        }
        Sheet::new("Plan", rows)
            .header_at(2)
            .with_widths(vec![48.0, 30.0])
    }

    /// The plan year by year, as its own table so it can be sorted, filtered and charted.
    fn projection_sheet(&self, plan: Option<&QuickPlanResult>) -> Sheet {
        let mut rows = vec![
            vec![Cell::Title("Projection".into())],
            vec![Cell::Note(
                "The current plan year by year, in today's dollars. Balances are the median, 10th and 90th percentile of the simulated futures.".into(),
            )],
        ];
        rows.push(
            [
                "Year",
                "Age",
                "Balance (median)",
                "Poor markets",
                "Strong markets",
                "Spending",
                "Taxes",
                "Earned income",
                "Social Security",
                "Withdrawals",
                "Required withdrawals",
            ]
            .iter()
            .map(|h| text(*h))
            .collect(),
        );
        let years = plan.map(|p| p.years.as_slice()).unwrap_or(&[]);
        if years.is_empty() {
            rows.push(vec![Cell::Note(
                "The plan couldn't run with the household as it is.".into(),
            )]);
        }
        for y in years {
            rows.push(vec![
                Cell::Number(y.year as f64),
                Cell::Int(y.age as i64),
                Cell::Money(y.p50_cents),
                Cell::Money(y.p10_cents),
                Cell::Money(y.p90_cents),
                Cell::Money(y.spending_cents),
                Cell::Money(y.taxes_cents),
                Cell::Money(y.earned_cents),
                Cell::Money(y.social_security_cents),
                Cell::Money(y.withdrawals_cents),
                Cell::Money(y.rmd_cents),
            ]);
        }
        Sheet::new("Projection", rows).header_at(2).with_filter()
    }

    fn scenario_sheet(
        &self,
        results: &[(String, Vec<String>, QuickPlanResult)],
        skipped: &[String],
    ) -> Sheet {
        let mut head = vec![text("")];
        head.extend(results.iter().map(|(n, _, _)| text(n)));
        let mut rows = vec![
            vec![Cell::Title("Scenarios".into())],
            vec![Cell::Note("The current plan beside each saved scenario, each from the same number of simulated futures.".into())],
            head,
        ];
        let metric = |label: &str, f: &dyn Fn(&QuickPlanResult) -> Cell| {
            let mut r = vec![text(label)];
            r.extend(results.iter().map(|(_, _, q)| f(q)));
            r
        };
        rows.push(metric("Chance the money lasts", &|q| {
            Cell::Percent(q.success_rate)
        }));
        rows.push(metric("Left at the end, typical", &|q| {
            Cell::Money(q.p50_cents)
        }));
        rows.push(metric("Left at the end, poor markets", &|q| {
            Cell::Money(q.p10_cents)
        }));
        rows.push(metric("Left at the end, strong markets", &|q| {
            Cell::Money(q.p90_cents)
        }));
        rows.push(metric(
            "Typical year the money runs out",
            &|q| match q.depleted_year {
                Some(y) => Cell::Number(y as f64),
                None => text("Never"),
            },
        ));
        let most = results.iter().map(|(_, d, _)| d.len()).max().unwrap_or(0);
        for i in 0..most {
            let mut r = vec![text(if i == 0 { "What changes" } else { "" })];
            r.extend(
                results
                    .iter()
                    .map(|(_, d, _)| text(d.get(i).cloned().unwrap_or_default())),
            );
            rows.push(r);
        }
        if results.len() <= 1 && skipped.is_empty() {
            rows.push(vec![]);
            rows.push(vec![Cell::Note(
                "No saved scenarios yet. Save one from a what-if in Golden to see it here.".into(),
            )]);
        }
        for s in skipped {
            rows.push(vec![Cell::Note(format!("Left out: {s}"))]);
        }
        let mut widths = vec![34.0];
        widths.extend(results.iter().map(|_| 24.0));
        Sheet::new("Scenarios", rows)
            .header_at(2)
            .with_widths(widths)
    }
}
