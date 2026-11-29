//! Saved percentage splits for mixed-use bills: a phone bill that is 60% business, or internet
//! split 50/50. Saving a split with "remember" stores its shares for that merchant; every
//! import then splits that merchant's new lines the same way. The parts always add up to the
//! line to the cent (the last part takes the rounding), so nothing is counted twice.
use crate::business::{far_future, far_past, same_merchant, side_filter};
use crate::transactions::SplitPart;
use crate::App;
use fin_ledger::normalize::{merchant_key, merchant_stem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SPLIT_RULES_KEY: &str = "split_rules";

/// One share of a saved split, in hundredths of a percent (6000 = 60%).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SplitShare {
    pub category: String,
    pub basis_points: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
}

/// Parts of `amount` cents by `shares`, rounded to the cent, with the last part taking what is
/// left so they add up exactly. None if any part would be zero or the shares don't make 100%.
pub fn parts_for(amount: i64, shares: &[SplitShare]) -> Option<Vec<SplitPart>> {
    if shares.len() < 2 || shares.iter().map(|s| s.basis_points).sum::<i64>() != 10_000 {
        return None;
    }
    let mut out = vec![];
    let mut used = 0;
    for (i, s) in shares.iter().enumerate() {
        let cents = if i + 1 == shares.len() {
            amount - used
        } else {
            // Round half away from zero.
            let raw = amount as i128 * s.basis_points as i128;
            let q = (raw.abs() + 5_000) / 10_000;
            (if raw < 0 { -q } else { q }) as i64
        };
        if cents == 0 {
            return None;
        }
        used += cents;
        out.push(SplitPart {
            category: s.category.clone(),
            cents,
            side: s.side.clone(),
        });
    }
    Some(out)
}

impl App {
    /// Save a split; with `remember`, keep its shares for the merchant and split its other
    /// unsplit lines (in open months) the same way. Removing a split with `remember` forgets
    /// the merchant's saved split. Returns how many other lines were split.
    pub fn save_split(
        &mut self,
        id: i64,
        parts: Vec<SplitPart>,
        remember: bool,
    ) -> Result<usize, String> {
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        let shares = shares_of(txn.amount.cents(), &parts)?;
        self.set_splits(id, parts)?;
        if !remember {
            return Ok(0);
        }
        let stem = merchant_stem(&txn.payee);
        if stem.is_empty() {
            return Ok(0);
        }
        let mut rules = self.split_rules();
        match shares {
            Some(s) => rules.insert(stem, s),
            None => rules.remove(&stem),
        };
        let json = serde_json::to_string(&rules).map_err(|e| e.to_string())?;
        self.db
            .set_setting(SPLIT_RULES_KEY, &json)
            .map_err(|e| e.to_string())?;
        self.apply_split_rules()
    }

    /// Saved splits by merchant stem.
    pub fn split_rules(&self) -> BTreeMap<String, Vec<SplitShare>> {
        self.db
            .get_setting(SPLIT_RULES_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    /// Split every unsplit line of a merchant with a saved split, in open months. Transfers and
    /// refunded pairs are left alone. Returns how many lines were split.
    pub(crate) fn apply_split_rules(&self) -> Result<usize, String> {
        let rules = self.split_rules();
        if rules.is_empty() {
            return Ok(0);
        }
        let have = self.db.all_splits().map_err(|e| e.to_string())?;
        let netted: std::collections::HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let mut done = 0;
        for t in self
            .db
            .txns_between(far_past(), far_future())
            .map_err(|e| e.to_string())?
        {
            if have.contains_key(&t.id)
                || netted.contains(&t.id)
                || t.category.as_deref() == Some("Transfer")
            {
                continue;
            }
            let key = merchant_key(&t.payee);
            let Some((_, shares)) = rules
                .iter()
                .filter(|(stem, _)| same_merchant(&key, stem))
                .max_by_key(|(stem, _)| stem.len())
            else {
                continue;
            };
            let Some(parts) = parts_for(t.amount.cents(), shares) else {
                continue;
            };
            if self.is_month_closed(t.day)? {
                continue;
            }
            let mut list = vec![];
            for p in parts {
                list.push((p.category, p.cents, side_filter(p.side.as_deref())?));
            }
            self.db
                .set_sided_splits(t.id, &list)
                .map_err(|e| e.to_string())?;
            done += 1;
        }
        Ok(done)
    }
}

/// The shares of a split, to the hundredth of a percent; None for no split. The last share
/// takes the rounding so they make exactly 100%.
fn shares_of(amount: i64, parts: &[SplitPart]) -> Result<Option<Vec<SplitShare>>, String> {
    if parts.is_empty() || amount == 0 {
        return Ok(None);
    }
    let mut out = vec![];
    let mut used = 0;
    for (i, p) in parts.iter().enumerate() {
        let bp = if i + 1 == parts.len() {
            10_000 - used
        } else {
            ((p.cents as f64 / amount as f64) * 10_000.0).round() as i64
        };
        used += bp;
        out.push(SplitShare {
            category: p.category.trim().to_string(),
            basis_points: bp,
            side: side_filter(p.side.as_deref())?.map(|s| s.as_str().to_string()),
        });
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(c: &str, bp: i64) -> SplitShare {
        SplitShare {
            category: c.into(),
            basis_points: bp,
            side: None,
        }
    }

    #[test]
    fn parts_always_add_up_to_the_line() {
        for amount in [-8_999, -1, -10_001, -33_333, 12_345] {
            let shares = [share("Phone", 6_000), share("Phone", 4_000)];
            match parts_for(amount, &shares) {
                Some(p) => assert_eq!(p.iter().map(|p| p.cents).sum::<i64>(), amount),
                None => assert_eq!(amount, -1, "only a 1 cent line can't be split"),
            }
        }
        let thirds = [share("A", 3_333), share("B", 3_333), share("C", 3_334)];
        let p = parts_for(-10_000, &thirds).unwrap();
        assert_eq!(
            p.iter().map(|p| p.cents).collect::<Vec<_>>(),
            [-3_333, -3_333, -3_334]
        );
    }

    #[test]
    fn shares_that_do_not_make_100_percent_are_refused() {
        assert!(parts_for(-1_000, &[share("A", 6_000), share("B", 3_000)]).is_none());
        assert!(parts_for(-1_000, &[share("A", 10_000)]).is_none());
    }

    #[test]
    fn shares_of_a_split_make_exactly_100_percent() {
        let parts = vec![
            SplitPart {
                category: "Phone".into(),
                cents: -5_399,
                side: Some("business".into()),
            },
            SplitPart {
                category: "Phone".into(),
                cents: -3_600,
                side: None,
            },
        ];
        let s = shares_of(-8_999, &parts).unwrap().unwrap();
        assert_eq!(s.iter().map(|s| s.basis_points).sum::<i64>(), 10_000);
        assert_eq!(s[0].basis_points, 6_000);
        assert_eq!(s[0].side.as_deref(), Some("business"));
    }
}
