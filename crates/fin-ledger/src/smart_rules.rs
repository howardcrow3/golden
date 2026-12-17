//! Smart rules: "when a line looks like this, do that". Richer than the learned merchant →
//! category rules in [`crate::rules`]: a rule can look at the merchant (contains, exact,
//! starts with), money in or out, an amount range, the account, whose money it is and the
//! current category, and it can set the category, rename the merchant, add tags, hide the
//! line from totals, put it on the personal or business side, or split it by percentages.
//!
//! Rules run top to bottom and every matching rule applies. For single-valued actions
//! (category, name, side, split) the later rule wins; tags add up; hide sticks once set.
//! Pure functions, no I/O: the app stores rules and applies the outcome.
use crate::normalize::merchant_key;
use crate::rules::Direction;
use serde::{Deserialize, Serialize};

/// How a rule compares the merchant text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextMatch {
    #[default]
    Contains,
    Exact,
    StartsWith,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MerchantCondition {
    #[serde(default)]
    pub how: TextMatch,
    pub text: String,
}

/// What a line must look like. Every field that is set must match; empty lists mean "any".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Conditions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merchant: Option<MerchantCondition>,
    /// Money in (income) or out (spending).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// Size of the amount in cents, ignoring sign, inclusive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_cents: Option<i64>,
    /// Account ids.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<i64>,
    /// Owner ids ("joint" or a household person id).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    /// The line's category now; "" stands for uncategorized.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
}

/// One percentage share of a split, in hundredths of a percent (6000 = 60%).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub category: String,
    pub basis_points: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
}

/// What to do with a matching line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Actions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Show the merchant under this name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub add_tags: Vec<String>,
    /// Leave the line out of spending, income and budgets (it still counts in the balance).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide: bool,
    /// "personal" or "business".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub split: Vec<Share>,
    /// Count the line toward this goal (the goal's id). The only action a rule can also take
    /// on transfer lines, since it changes no category or amount.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartRule {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub when: Conditions,
    #[serde(default)]
    pub then: Actions,
}

fn yes() -> bool {
    true
}

/// The facts about a line a rule can look at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facts<'a> {
    pub payee: &'a str,
    pub cents: i64,
    pub account: i64,
    pub owner: &'a str,
    pub category: Option<&'a str>,
    /// The parent of the line's category, when it is a subcategory: a rule on a parent
    /// category matches its subcategories too.
    pub parent: Option<&'a str>,
}

/// The combined effect of every rule that matched a line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub category: Option<String>,
    pub rename: Option<String>,
    pub add_tags: Vec<String>,
    pub hide: bool,
    pub side: Option<String>,
    pub split: Vec<Share>,
    pub goal: Option<String>,
    /// Ids of the rules that matched, in order.
    pub rules: Vec<i64>,
}

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

impl MerchantCondition {
    pub fn matches(&self, payee: &str) -> bool {
        let want = norm(&self.text);
        if want.is_empty() {
            return true;
        }
        let raw = norm(payee);
        let key = merchant_key(payee);
        let want_key = merchant_key(&self.text);
        match self.how {
            TextMatch::Contains => raw.contains(&want) || key.contains(&want),
            TextMatch::StartsWith => raw.starts_with(&want) || key.starts_with(&want),
            TextMatch::Exact => raw == want || (!want_key.is_empty() && key == want_key),
        }
    }
}

impl Conditions {
    pub fn is_empty(&self) -> bool {
        self.merchant
            .as_ref()
            .is_none_or(|m| m.text.trim().is_empty())
            && self.direction.is_none()
            && self.min_cents.is_none()
            && self.max_cents.is_none()
            && self.accounts.is_empty()
            && self.owners.is_empty()
            && self.categories.is_empty()
    }

    pub fn matches(&self, f: &Facts) -> bool {
        if let Some(m) = &self.merchant {
            if !m.matches(f.payee) {
                return false;
            }
        }
        match self.direction {
            Some(Direction::In) if f.cents <= 0 => return false,
            Some(Direction::Out) if f.cents >= 0 => return false,
            _ => {}
        }
        let size = f.cents.abs();
        if self.min_cents.is_some_and(|m| size < m) || self.max_cents.is_some_and(|m| size > m) {
            return false;
        }
        if !self.accounts.is_empty() && !self.accounts.contains(&f.account) {
            return false;
        }
        if !self.owners.is_empty() && !self.owners.iter().any(|o| o == f.owner) {
            return false;
        }
        if !self.categories.is_empty() {
            let now = f.category.unwrap_or("");
            if !self.categories.iter().any(|c| {
                c.eq_ignore_ascii_case(now) || f.parent.is_some_and(|p| c.eq_ignore_ascii_case(p))
            }) {
                return false;
            }
        }
        true
    }
}

impl Actions {
    pub fn is_empty(&self) -> bool {
        self.category.is_none()
            && self.rename.is_none()
            && self.add_tags.is_empty()
            && !self.hide
            && self.side.is_none()
            && self.split.is_empty()
            && self.goal.is_none()
    }
}

impl SmartRule {
    /// Why the rule can't be saved, if anything.
    pub fn problem(&self) -> Option<String> {
        if self.when.is_empty() {
            return Some("Add at least one condition.".into());
        }
        if self.then.is_empty() {
            return Some("Add at least one action.".into());
        }
        if let (Some(a), Some(b)) = (self.when.min_cents, self.when.max_cents) {
            if a > b {
                return Some("The smallest amount is more than the largest.".into());
            }
        }
        if self.when.min_cents.is_some_and(|c| c < 0) || self.when.max_cents.is_some_and(|c| c < 0)
        {
            return Some("Amounts are sizes; leave out the minus sign.".into());
        }
        if self
            .then
            .category
            .as_ref()
            .is_some_and(|c| c.trim().is_empty())
        {
            return Some("Pick a category.".into());
        }
        if self
            .then
            .rename
            .as_ref()
            .is_some_and(|c| c.trim().is_empty())
        {
            return Some("Give the new merchant name.".into());
        }
        if self.then.goal.as_ref().is_some_and(|g| g.trim().is_empty()) {
            return Some("Pick a goal.".into());
        }
        if let Some(s) = &self.then.side {
            if s != "personal" && s != "business" {
                return Some("Side must be personal or business.".into());
            }
        }
        if !self.then.split.is_empty() {
            if self.then.split.len() < 2 {
                return Some("A split needs at least two parts.".into());
            }
            if self.then.split.iter().any(|s| s.basis_points <= 0) {
                return Some("Every part of a split needs a share above 0%.".into());
            }
            if self.then.split.iter().map(|s| s.basis_points).sum::<i64>() != 10_000 {
                return Some("Split shares must add up to 100%.".into());
            }
            if self.then.split.iter().any(|s| s.category.trim().is_empty()) {
                return Some("Every part of a split needs a category.".into());
            }
            if self.then.category.is_some() {
                return Some("Split a line or give it one category, not both.".into());
            }
        }
        None
    }

    /// A short plain-English description, for lists.
    pub fn describe(&self) -> String {
        let mut when = vec![];
        if let Some(m) = &self.when.merchant {
            let how = match m.how {
                TextMatch::Contains => "contains",
                TextMatch::Exact => "is",
                TextMatch::StartsWith => "starts with",
            };
            when.push(format!("merchant {how} \"{}\"", m.text.trim()));
        }
        match self.when.direction {
            Some(Direction::In) => when.push("money in".into()),
            Some(Direction::Out) => when.push("money out".into()),
            None => {}
        }
        let dollars = |c: i64| format!("${}.{:02}", c / 100, c % 100);
        match (self.when.min_cents, self.when.max_cents) {
            (Some(a), Some(b)) if a == b => when.push(format!("amount {}", dollars(a))),
            (Some(a), Some(b)) => when.push(format!("amount {} to {}", dollars(a), dollars(b))),
            (Some(a), None) => when.push(format!("amount at least {}", dollars(a))),
            (None, Some(b)) => when.push(format!("amount up to {}", dollars(b))),
            (None, None) => {}
        }
        if !self.when.accounts.is_empty() {
            when.push(plural(self.when.accounts.len(), "account"));
        }
        if !self.when.owners.is_empty() {
            when.push(plural(self.when.owners.len(), "owner"));
        }
        if !self.when.categories.is_empty() {
            let c: Vec<&str> = self
                .when
                .categories
                .iter()
                .map(|c| if c.is_empty() { "uncategorized" } else { c })
                .collect();
            when.push(format!("category {}", c.join(" or ")));
        }
        let mut then = vec![];
        if let Some(n) = &self.then.rename {
            then.push(format!("rename to \"{}\"", n.trim()));
        }
        if let Some(c) = &self.then.category {
            then.push(format!("file under {c}"));
        }
        if !self.then.split.is_empty() {
            let parts: Vec<String> = self
                .then
                .split
                .iter()
                .map(|s| format!("{}% {}", pct(s.basis_points), s.category))
                .collect();
            then.push(format!("split {}", parts.join(" / ")));
        }
        if !self.then.add_tags.is_empty() {
            then.push(format!("tag {}", self.then.add_tags.join(", ")));
        }
        if let Some(s) = &self.then.side {
            then.push(format!("mark {s}"));
        }
        if self.then.hide {
            then.push("hide from totals".into());
        }
        if self.then.goal.is_some() {
            then.push("count toward a goal".into());
        }
        format!("When {}: {}", when.join(", "), then.join(", "))
    }
}

fn plural(n: usize, w: &str) -> String {
    if n == 1 {
        format!("1 {w}")
    } else {
        format!("{n} {w}s")
    }
}

fn pct(bp: i64) -> String {
    if bp % 100 == 0 {
        (bp / 100).to_string()
    } else {
        format!("{}.{:02}", bp / 100, bp % 100)
            .trim_end_matches('0')
            .to_string()
    }
}

/// Run `rules` in order over one line. None when no enabled rule matched.
pub fn evaluate(rules: &[SmartRule], f: &Facts) -> Option<Outcome> {
    let mut out = Outcome::default();
    for r in rules.iter().filter(|r| r.enabled && !r.when.is_empty()) {
        if !r.when.matches(f) {
            continue;
        }
        out.rules.push(r.id);
        let a = &r.then;
        if let Some(c) = &a.category {
            out.category = Some(c.trim().to_string());
            out.split.clear();
        }
        if let Some(n) = &a.rename {
            out.rename = Some(n.trim().to_string());
        }
        for t in &a.add_tags {
            let t = t.trim();
            if !t.is_empty() && !out.add_tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                out.add_tags.push(t.to_string());
            }
        }
        out.hide |= a.hide;
        if let Some(s) = &a.side {
            out.side = Some(s.clone());
        }
        if !a.split.is_empty() {
            out.split = a.split.clone();
            out.category = None;
        }
        if let Some(g) = &a.goal {
            out.goal = Some(g.trim().to_string());
        }
    }
    (!out.rules.is_empty()).then_some(out)
}

/// The next free rule id.
pub fn next_id(rules: &[SmartRule]) -> i64 {
    rules.iter().map(|r| r.id).max().unwrap_or(0) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(payee: &str, cents: i64) -> Facts<'_> {
        Facts {
            payee,
            cents,
            account: 1,
            owner: "joint",
            category: None,
            parent: None,
        }
    }

    fn merchant(how: TextMatch, text: &str) -> Conditions {
        Conditions {
            merchant: Some(MerchantCondition {
                how,
                text: text.into(),
            }),
            ..Default::default()
        }
    }

    fn rule(id: i64, when: Conditions, then: Actions) -> SmartRule {
        SmartRule {
            id,
            name: String::new(),
            enabled: true,
            when,
            then,
        }
    }

    fn cat(c: &str) -> Actions {
        Actions {
            category: Some(c.into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_rule_can_count_lines_toward_a_goal() {
        let r = rule(
            1,
            merchant(TextMatch::Contains, "ally"),
            Actions {
                goal: Some("abc123abc123".into()),
                ..Default::default()
            },
        );
        assert!(r.problem().is_none());
        assert!(r.describe().contains("count toward a goal"));
        let o = evaluate(&[r], &line("ALLY BANK TRANSFER", -50_000)).unwrap();
        assert_eq!(o.goal.as_deref(), Some("abc123abc123"));
        let blank = rule(
            2,
            merchant(TextMatch::Contains, "x"),
            Actions {
                goal: Some(" ".into()),
                ..Default::default()
            },
        );
        assert_eq!(blank.problem().as_deref(), Some("Pick a goal."));
    }

    #[test]
    fn merchant_contains_matches_raw_and_cleaned_text() {
        let m = MerchantCondition {
            how: TextMatch::Contains,
            text: "Trader Joe".into(),
        };
        assert!(m.matches("POS DEBIT 10/17 TRADER JOE'S #123 SEATTLE WA"));
        assert!(!m.matches("WHOLE FOODS"));
    }

    #[test]
    fn merchant_exact_ignores_store_numbers_and_noise() {
        let m = MerchantCondition {
            how: TextMatch::Exact,
            text: "Starbucks Store".into(),
        };
        assert!(m.matches("CHECKCARD 1017 STARBUCKS STORE 5531"));
        assert!(!m.matches("STARBUCKS STORE SEATTLE"));
    }

    #[test]
    fn merchant_starts_with() {
        let m = MerchantCondition {
            how: TextMatch::StartsWith,
            text: "amzn".into(),
        };
        assert!(m.matches("AMZN Mktp US*2K4"));
        assert!(!m.matches("REFUND FROM AMZN"));
        // Bank noise words before the merchant don't count.
        assert!(m.matches("POS DEBIT AMZN MKTP"));
    }

    #[test]
    fn amount_range_is_inclusive_and_ignores_sign() {
        let c = Conditions {
            min_cents: Some(1_000),
            max_cents: Some(2_000),
            ..Default::default()
        };
        assert!(c.matches(&line("x", -1_000)));
        assert!(c.matches(&line("x", 2_000)));
        assert!(!c.matches(&line("x", -999)));
        assert!(!c.matches(&line("x", 2_001)));
    }

    #[test]
    fn a_parent_category_matches_its_subcategories() {
        let c = Conditions {
            categories: vec!["Food".into()],
            ..Default::default()
        };
        let mut f = line("x", -500);
        f.category = Some("Groceries");
        assert!(!c.matches(&f), "not a subcategory of Food");
        f.parent = Some("Food");
        assert!(c.matches(&f), "Groceries sits under Food");
        f.category = Some("Food");
        f.parent = None;
        assert!(c.matches(&f), "Food itself");
    }

    #[test]
    fn direction_account_owner_category_filters() {
        let c = Conditions {
            direction: Some(Direction::Out),
            accounts: vec![2],
            owners: vec!["1".into()],
            categories: vec!["".into()],
            ..Default::default()
        };
        let mut f = line("x", -500);
        assert!(!c.matches(&f), "wrong account");
        f.account = 2;
        assert!(!c.matches(&f), "wrong owner");
        f.owner = "1";
        assert!(c.matches(&f), "uncategorized matches \"\"");
        f.category = Some("Groceries");
        assert!(!c.matches(&f), "has a category");
        f.category = None;
        f.cents = 500;
        assert!(!c.matches(&f), "money in");
    }

    #[test]
    fn later_rules_win_single_values_and_tags_add_up() {
        let rules = vec![
            rule(
                1,
                merchant(TextMatch::Contains, "costco"),
                Actions {
                    category: Some("Groceries".into()),
                    add_tags: vec!["bulk".into()],
                    ..Default::default()
                },
            ),
            rule(
                2,
                Conditions {
                    min_cents: Some(20_000),
                    ..merchant(TextMatch::Contains, "costco")
                },
                Actions {
                    category: Some("Household".into()),
                    add_tags: vec!["Bulk".into(), "big".into()],
                    rename: Some("Costco".into()),
                    ..Default::default()
                },
            ),
        ];
        let small = evaluate(&rules, &line("COSTCO WHSE #1", -5_000)).unwrap();
        assert_eq!(small.category.as_deref(), Some("Groceries"));
        assert_eq!(small.rules, vec![1]);
        let big = evaluate(&rules, &line("COSTCO WHSE #1", -25_000)).unwrap();
        assert_eq!(big.category.as_deref(), Some("Household"));
        assert_eq!(big.add_tags, vec!["bulk", "big"]);
        assert_eq!(big.rename.as_deref(), Some("Costco"));
        assert_eq!(big.rules, vec![1, 2]);
    }

    #[test]
    fn disabled_rules_and_no_match_give_none() {
        let mut r = rule(
            1,
            merchant(TextMatch::Contains, "netflix"),
            cat("Streaming"),
        );
        assert!(evaluate(std::slice::from_ref(&r), &line("NETFLIX.COM", -1599)).is_some());
        r.enabled = false;
        assert!(evaluate(&[r], &line("NETFLIX.COM", -1599)).is_none());
        let r = rule(
            1,
            merchant(TextMatch::Contains, "netflix"),
            cat("Streaming"),
        );
        assert!(evaluate(&[r], &line("HULU", -1599)).is_none());
    }

    #[test]
    fn a_split_replaces_an_earlier_category_and_back() {
        let split = vec![
            Share {
                category: "Phone".into(),
                basis_points: 4_000,
                side: None,
            },
            Share {
                category: "Business phone".into(),
                basis_points: 6_000,
                side: Some("business".into()),
            },
        ];
        let rules = vec![
            rule(1, merchant(TextMatch::Contains, "verizon"), cat("Phone")),
            rule(
                2,
                merchant(TextMatch::Contains, "verizon"),
                Actions {
                    split: split.clone(),
                    ..Default::default()
                },
            ),
        ];
        let o = evaluate(&rules, &line("VERIZON WIRELESS", -9_000)).unwrap();
        assert_eq!(o.category, None);
        assert_eq!(o.split, split);
    }

    #[test]
    fn hide_sticks_once_set() {
        let rules = vec![
            rule(
                1,
                merchant(TextMatch::Contains, "venmo"),
                Actions {
                    hide: true,
                    ..Default::default()
                },
            ),
            rule(2, merchant(TextMatch::Contains, "venmo"), cat("Gifts")),
        ];
        let o = evaluate(&rules, &line("VENMO PAYMENT", -2_000)).unwrap();
        assert!(o.hide);
        assert_eq!(o.category.as_deref(), Some("Gifts"));
    }

    #[test]
    fn problems_block_saving_bad_rules() {
        let ok = rule(1, merchant(TextMatch::Contains, "x"), cat("A"));
        assert_eq!(ok.problem(), None);
        let no_when = rule(1, Conditions::default(), cat("A"));
        assert!(no_when.problem().unwrap().contains("condition"));
        let no_then = rule(1, merchant(TextMatch::Contains, "x"), Actions::default());
        assert!(no_then.problem().unwrap().contains("action"));
        let backwards = rule(
            1,
            Conditions {
                min_cents: Some(5),
                max_cents: Some(1),
                ..Default::default()
            },
            cat("A"),
        );
        assert!(backwards.problem().is_some());
        let bad_split = rule(
            1,
            merchant(TextMatch::Contains, "x"),
            Actions {
                split: vec![
                    Share {
                        category: "A".into(),
                        basis_points: 5_000,
                        side: None,
                    },
                    Share {
                        category: "B".into(),
                        basis_points: 4_000,
                        side: None,
                    },
                ],
                ..Default::default()
            },
        );
        assert!(bad_split.problem().unwrap().contains("100%"));
        let bad_side = rule(
            1,
            merchant(TextMatch::Contains, "x"),
            Actions {
                side: Some("work".into()),
                ..Default::default()
            },
        );
        assert!(bad_side.problem().is_some());
    }

    #[test]
    fn blank_merchant_text_is_not_a_condition() {
        let r = rule(1, merchant(TextMatch::Contains, "  "), cat("A"));
        assert!(r.problem().is_some());
        assert!(evaluate(&[r], &line("anything", -1)).is_none());
    }

    #[test]
    fn describe_reads_like_a_sentence() {
        let r = rule(
            1,
            Conditions {
                direction: Some(Direction::Out),
                min_cents: Some(10_000),
                ..merchant(TextMatch::Contains, "Costco")
            },
            Actions {
                category: Some("Household".into()),
                add_tags: vec!["bulk".into()],
                hide: true,
                ..Default::default()
            },
        );
        assert_eq!(
            r.describe(),
            "When merchant contains \"Costco\", money out, amount at least $100.00: \
             file under Household, tag bulk, hide from totals"
        );
    }

    #[test]
    fn json_round_trip_and_defaults() {
        let r = rule(
            7,
            merchant(TextMatch::Exact, "Shell"),
            Actions {
                side: Some("business".into()),
                ..Default::default()
            },
        );
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<SmartRule>(&json).unwrap(), r);
        let lean: SmartRule =
            serde_json::from_str(r#"{"id":3,"when":{"minCents":5},"then":{"hide":true}}"#).unwrap();
        assert!(lean.enabled);
        assert_eq!(lean.when.min_cents, Some(5));
        assert!(lean.then.hide);
        assert_eq!(next_id(&[r, lean]), 8);
    }
}
