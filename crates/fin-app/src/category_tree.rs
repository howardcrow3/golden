//! The Categories screen: every category as a two-level tree (parent > subcategory) with what
//! was spent or earned in a period and its budget, rolled up into the parents.
//!
//! Each dollar is counted once: a line sits in exactly one category, a parent's total is its
//! own lines plus its subcategories', and the header sums top-level categories only. A budget
//! on a parent covers its subcategories; with none, the parent shows the sum of theirs.
use crate::budget::{convert_monthly, TOTAL};
use crate::{grain_of, App};
use fin_db::ledger::Metric;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryNode {
    pub name: String,
    /// expense, income or transfer.
    pub kind: String,
    /// Spent (expense) or earned (income) in the period, subcategories included.
    pub cents: i64,
    /// Filed directly on this category (a parent's own lines; equals `cents` for a leaf).
    pub own_cents: i64,
    /// The budget for the period: its own, or for a parent with none, its subcategories' sum.
    pub budget_cents: Option<i64>,
    /// True when `budget_cents` is the sum of the subcategories' budgets.
    pub budget_from_children: bool,
    pub hidden: bool,
    pub children: Vec<CategoryNode>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryOverview {
    /// The period shown, like 2026-12.
    pub period: String,
    /// Spending in the period, each dollar once (transfers and hidden categories left out).
    pub spent_cents: i64,
    /// The overall budget when set, otherwise the sum of top-level budgets.
    pub budget_cents: i64,
    pub income_cents: i64,
    pub expense: Vec<CategoryNode>,
    pub income: Vec<CategoryNode>,
    /// Hidden categories and Transfer: kept out of budgets and totals.
    pub excluded: Vec<CategoryNode>,
}

impl App {
    /// The category tree for the period containing `day`, for one side or all.
    pub fn category_overview(
        &self,
        day: &str,
        grain: &str,
        side: Option<&str>,
    ) -> Result<CategoryOverview, String> {
        let g = grain_of(grain)?;
        let p = fin_core::PeriodKey::containing(g, crate::parse_day(day)?);
        let (_, spend_side) = self.budget_scope_pub(side)?;
        let parents = self.category_parents();
        let totals = |m: Metric| -> Result<BTreeMap<String, i64>, String> {
            Ok(self
                .db
                .side_category_totals(p, m, spend_side)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(c, v)| (c, v.cents()))
                .collect())
        };
        let spent = totals(Metric::Spending)?;
        let earned = totals(Metric::Income)?;
        let budgets = self.side_budgets(side)?;
        let mut list = self.category_list()?;
        // Lines with no category show as Uncategorized so every dollar is somewhere.
        for name in spent.keys().chain(earned.keys()) {
            if !list.iter().any(|c| &c.name == name) {
                list.push(crate::categories::CategoryRow {
                    name: name.clone(),
                    kind: if spent.contains_key(name) {
                        "expense".into()
                    } else {
                        "income".into()
                    },
                    lines: 0,
                    hidden: false,
                    group: None,
                    parent: None,
                    children: vec![],
                    locked: false,
                });
            }
        }
        let budget_of = |name: &str| -> Result<Option<i64>, String> {
            budgets
                .monthly
                .get(name)
                .map(|m| convert_monthly(*m, grain))
                .transpose()
        };
        let excluded_name = |c: &crate::categories::CategoryRow| c.hidden || c.kind == "transfer";
        let kind_of: BTreeMap<String, String> = list
            .iter()
            .map(|c| (c.name.clone(), c.kind.clone()))
            .collect();
        let hidden_of: BTreeMap<String, bool> = list
            .iter()
            .map(|c| (c.name.clone(), excluded_name(c)))
            .collect();

        let leaf = |name: &str| -> Result<CategoryNode, String> {
            let kind = kind_of
                .get(name)
                .cloned()
                .unwrap_or_else(|| "expense".into());
            let own = if kind == "income" {
                earned.get(name).copied().unwrap_or(0)
            } else {
                spent.get(name).copied().unwrap_or(0)
            };
            Ok(CategoryNode {
                name: name.to_string(),
                budget_cents: if kind == "expense" {
                    budget_of(name)?
                } else {
                    None
                },
                budget_from_children: false,
                hidden: hidden_of.get(name).copied().unwrap_or(false),
                kind,
                cents: own,
                own_cents: own,
                children: vec![],
            })
        };

        let order = self.category_order();
        let rank = |n: &str| order.iter().position(|o| o == n).unwrap_or(usize::MAX);
        let mut tops: Vec<CategoryNode> = vec![];
        let mut excluded: Vec<CategoryNode> = vec![];
        for c in &list {
            if parents.contains_key(&c.name) {
                continue;
            }
            let mut node = leaf(&c.name)?;
            for child in list
                .iter()
                .filter(|x| parents.get(&x.name) == Some(&c.name))
            {
                let n = leaf(&child.name)?;
                if n.hidden {
                    excluded.push(n);
                } else {
                    node.children.push(n);
                }
            }
            if !node.children.is_empty() {
                node.cents = node.own_cents + node.children.iter().map(|n| n.cents).sum::<i64>();
                if node.budget_cents.is_none() && node.kind == "expense" {
                    let sum: Option<i64> = node
                        .children
                        .iter()
                        .filter_map(|n| n.budget_cents)
                        .reduce(|a, b| a + b);
                    if sum.is_some() {
                        node.budget_cents = sum;
                        node.budget_from_children = true;
                    }
                }
                node.children
                    .sort_by(|a, b| b.cents.cmp(&a.cents).then(a.name.cmp(&b.name)));
                node.children.sort_by_key(|n| rank(&n.name));
            }
            if node.hidden {
                excluded.push(node);
            } else {
                tops.push(node);
            }
        }
        tops.sort_by(|a, b| {
            let has = |n: &CategoryNode| !n.children.is_empty();
            b.cents
                .cmp(&a.cents)
                .then(has(b).cmp(&has(a)))
                .then(a.name.cmp(&b.name))
        });
        // The person's own order (drag and drop) wins; the rest follow biggest first.
        tops.sort_by_key(|n| rank(&n.name));
        excluded.sort_by(|a, b| a.name.cmp(&b.name));
        let (income, expense): (Vec<_>, Vec<_>) =
            tops.into_iter().partition(|n| n.kind == "income");
        let excluded_names: Vec<&str> = excluded
            .iter()
            .flat_map(|n| std::iter::once(n).chain(n.children.iter()))
            .map(|n| n.name.as_str())
            .collect();
        // Totals: each dollar once, hidden categories (and Transfer, already out) excluded.
        let counted = |m: &BTreeMap<String, i64>| -> i64 {
            m.iter()
                .filter(|(c, _)| !excluded_names.contains(&c.as_str()))
                .map(|(_, v)| v)
                .sum()
        };
        let budget_cents = match budgets.monthly.get(TOTAL) {
            Some(t) => convert_monthly(*t, grain)?,
            None => expense.iter().filter_map(|n| n.budget_cents).sum(),
        };
        Ok(CategoryOverview {
            period: p.to_string(),
            spent_cents: counted(&spent),
            budget_cents,
            income_cents: counted(&earned),
            expense,
            income,
            excluded,
        })
    }
}
