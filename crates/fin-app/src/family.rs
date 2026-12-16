//! The family timeline: the years each person in the household reaches the ages that matter
//! for money (retirement, Social Security, Medicare, required withdrawals) and the years each
//! child reaches school, college and the end of the child tax credit. Worked out from the saved
//! household's birth dates and plans, so there is one place to enter them.
use crate::household::Household;
use chrono::{Datelike, Months, NaiveDate};
use fin_plan::params::{Assumptions, Picks};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LifeEvent {
    /// What happens, for code: "retire", "ss_claim", "medicare", "rmd", "college_start" and so on.
    pub key: String,
    /// The person's saved id for adults, or "child-<n>" for the n-th child (counted from 0).
    pub who_id: String,
    /// The person's name as entered (or "You", "Person 2", "Child 1" when blank).
    pub who: String,
    /// "adult" or "child".
    pub kind: String,
    /// What happens, in words.
    pub label: String,
    pub year: i32,
    /// Age then, as shown: "65", "59½".
    pub age: String,
    /// The exact day when it is known (YYYY-MM-DD), for markers on a chart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

/// Every event from this year to the first person's age 100, in date order.
pub fn timeline(h: &Household, today: NaiveDate) -> Vec<LifeEvent> {
    let picks: Picks = h.picks.clone();
    let claim_age = Assumptions::defaults()
        .value("ss_claim_age", &picks)
        .map_or(67, |v| v.round() as i32);
    let mut out = Vec::new();
    for (i, p) in h.people.iter().enumerate() {
        let Ok(birth) = NaiveDate::parse_from_str(p.birth_date.trim(), "%Y-%m-%d") else {
            continue;
        };
        let who = if p.name.trim().is_empty() {
            if i == 0 {
                "You".to_string()
            } else {
                format!("Person {}", i + 1)
            }
        } else {
            p.name.trim().to_string()
        };
        let who_id = if p.id.is_empty() {
            format!("person-{i}")
        } else {
            p.id.clone()
        };
        let mut add = |key: &str, label: String, months: u32| {
            let Some(d) = birth.checked_add_months(Months::new(months)) else {
                return;
            };
            let age = if months.is_multiple_of(12) {
                (months / 12).to_string()
            } else if months % 12 == 6 {
                format!("{}½", months / 12)
            } else {
                format!("{} and {} months", months / 12, months % 12)
            };
            out.push(LifeEvent {
                key: key.into(),
                who_id: who_id.clone(),
                who: who.clone(),
                kind: "adult".into(),
                label,
                year: d.year(),
                age,
                date: Some(d.format("%Y-%m-%d").to_string()),
            });
        };
        let y = |a: i32| (a.max(0) as u32) * 12;
        add(
            "catch_up",
            "Catch-up contributions to 401(k) and IRA allowed".into(),
            y(50),
        );
        add(
            "penalty_free",
            "Retirement accounts can be drawn without the 10% penalty".into(),
            59 * 12 + 6,
        );
        add(
            "ss_earliest",
            "Earliest age to claim Social Security".into(),
            y(62),
        );
        add("medicare", "Medicare eligibility".into(), y(65));
        let fra = fin_plan::ss::fra_months(birth.year());
        add(
            "ss_full",
            "Full Social Security retirement age".into(),
            fra as u32,
        );
        add(
            "ss_max",
            "Social Security stops growing by waiting".into(),
            y(70),
        );
        add(
            "qcd",
            "Can give to charity straight from an IRA".into(),
            70 * 12 + 6,
        );
        add(
            "rmd",
            "Required withdrawals from pre-tax accounts begin".into(),
            y(fin_plan::rmd::start_age(birth.year())),
        );
        add("retire", "Plans to retire".into(), y(p.retire_age));
        if p.ss_annual_cents > 0 {
            add(
                "ss_claim",
                format!("Claims Social Security (plan assumes age {claim_age})"),
                y(claim_age),
            );
        }
        // A plan that counts a partner's death (the surviving partner what-if).
        if let Some(sv) = h.survivor.as_ref().filter(|s| s.on && h.people.len() >= 2) {
            let age = sv.death_age_or_default();
            if sv.person == i {
                add(
                    "death",
                    "Dies in this plan (surviving partner)".into(),
                    y(age),
                );
            } else if let Some(dead) = h
                .people
                .get(sv.person)
                .and_then(|d| NaiveDate::parse_from_str(d.birth_date.trim(), "%Y-%m-%d").ok())
            {
                // The survivor's age in the first year after the death.
                let first = dead.year() + age + 1;
                add(
                    "survivor",
                    "Plans alone as the surviving partner".into(),
                    y(first - birth.year()),
                );
            }
        }
    }
    for (i, c) in h.children.iter().enumerate() {
        let who = if c.name.trim().is_empty() {
            format!("Child {}", i + 1)
        } else {
            c.name.trim().to_string()
        };
        let born = c.year_born();
        let birth = c
            .birth_date
            .as_deref()
            .and_then(|d| NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok());
        let mut add = |key: &str, label: String, age: i32| {
            let date = birth
                .and_then(|b| b.checked_add_months(Months::new((age.max(0) as u32) * 12)))
                .map(|d| d.format("%Y-%m-%d").to_string());
            out.push(LifeEvent {
                key: key.into(),
                who_id: format!("child-{i}"),
                who: who.clone(),
                kind: "child".into(),
                label,
                year: born + age,
                age: age.to_string(),
                date,
            });
        };
        if c.relation() == "dependent" {
            continue; // an adult relative: no school or college ages
        }
        add("born", "Born".into(), 0);
        add("school", "Starts kindergarten".into(), 5);
        if c.childcare_cents > 0 {
            add(
                "childcare_end",
                "Childcare costs end".into(),
                fin_plan::family::CHILDCARE_THROUGH_AGE + 1,
            );
        }
        add(
            "credit_end",
            "Child tax credit ends".into(),
            fin_plan::family::CREDIT_UNDER_AGE,
        );
        let start = c.college_start_age();
        let years = c.college_year_count();
        add(
            "college_start",
            format!("Starts college ({years} years planned)"),
            start,
        );
        add("college_end", "Finishes college".into(), start + years);
        add("insurance_end", "Ages off your health insurance".into(), 26);
    }
    let horizon = h
        .people
        .first()
        .and_then(|p| NaiveDate::parse_from_str(p.birth_date.trim(), "%Y-%m-%d").ok())
        .map_or(today.year() + 80, |b| b.year() + 100);
    let this_year = today.year();
    out.retain(|e| e.year >= this_year && e.year <= horizon);
    out.sort_by(|a, b| {
        (a.year, a.date.as_deref().unwrap_or("9999"), &a.who_id).cmp(&(
            b.year,
            b.date.as_deref().unwrap_or("9999"),
            &b.who_id,
        ))
    });
    out
}

#[cfg(test)]
mod survivor_tests {
    use super::*;
    use crate::household::{PersonRow, SurvivorRow};

    #[test]
    fn a_counted_death_and_the_survivor_are_on_the_timeline() {
        let today = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let mut h = Household::sample();
        h.people.push(PersonRow {
            name: "Sam".into(),
            birth_date: "1983-03-01".into(),
            retire_age: 65,
            ..Default::default()
        });
        assert!(!timeline(&h, today).iter().any(|e| e.key == "death"));
        h.survivor = Some(SurvivorRow {
            on: true,
            death_age: Some(80),
            ..Default::default()
        });
        let t = timeline(&h, today);
        let death = t.iter().find(|e| e.key == "death").unwrap();
        assert_eq!((death.year, death.who.as_str()), (2061, "You"));
        let alone = t.iter().find(|e| e.key == "survivor").unwrap();
        assert_eq!((alone.year, alone.who.as_str()), (2062, "Sam"));
        // Settings kept but not counted: nothing on the timeline.
        h.survivor.as_mut().unwrap().on = false;
        assert!(!timeline(&h, today).iter().any(|e| e.key == "survivor"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::household::{ChildRow, PersonRow};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
    }

    fn household() -> Household {
        let mut h = Household::sample();
        h.people = vec![
            PersonRow {
                id: "aaa".into(),
                name: "Alex".into(),
                birth_date: "1965-03-10".into(),
                retire_age: 63,
                ss_annual_cents: 3_000_000,
                relationship: None,
            },
            PersonRow {
                id: "bbb".into(),
                name: "".into(),
                birth_date: "1968-09-01".into(),
                retire_age: 65,
                ss_annual_cents: 0,
                relationship: Some("partner".into()),
            },
        ];
        h.children = vec![ChildRow {
            name: "Kim".into(),
            birth_year: 2012,
            birth_date: Some("2012-08-20".into()),
            college_cents: 3_000_000,
            ..Default::default()
        }];
        h
    }

    fn find<'a>(t: &'a [LifeEvent], who: &str, key: &str) -> Option<&'a LifeEvent> {
        t.iter().find(|e| e.who_id == who && e.key == key)
    }

    #[test]
    fn adults_get_the_ages_that_matter() {
        let t = timeline(&household(), today());
        let r = find(&t, "aaa", "retire").unwrap();
        assert_eq!((r.year, r.age.as_str()), (2028, "63"));
        let m = find(&t, "aaa", "medicare").unwrap();
        assert_eq!(m.date.as_deref(), Some("2030-03-10"));
        // Born 1960 or later: full retirement age 67, required withdrawals at 75.
        assert_eq!(find(&t, "aaa", "ss_full").unwrap().year, 2032);
        assert_eq!(find(&t, "aaa", "rmd").unwrap().year, 2040);
        // 59½ for the second person, born September 1968.
        let p = find(&t, "bbb", "penalty_free").unwrap();
        assert_eq!(
            (p.age.as_str(), p.date.as_deref()),
            ("59½", Some("2028-03-01"))
        );
        assert_eq!(find(&t, "bbb", "medicare").unwrap().who, "Person 2");
    }

    #[test]
    fn social_security_claim_follows_the_picked_age_and_only_with_a_benefit() {
        let mut h = household();
        h.picks.insert("ss_claim_age".into(), "Age 70".into());
        let t = timeline(&h, today());
        assert_eq!(find(&t, "aaa", "ss_claim").unwrap().year, 2035);
        assert!(find(&t, "bbb", "ss_claim").is_none());
    }

    #[test]
    fn children_get_school_college_and_credit_years() {
        let mut h = household();
        h.children[0].college_age = Some(19);
        h.children[0].college_years = Some(2);
        let t = timeline(&h, today());
        assert_eq!(find(&t, "child-0", "credit_end").unwrap().year, 2029);
        let c = find(&t, "child-0", "college_start").unwrap();
        assert_eq!((c.year, c.date.as_deref()), (2031, Some("2031-08-20")));
        assert!(c.label.contains("2 years"));
        assert_eq!(find(&t, "child-0", "college_end").unwrap().year, 2033);
        // Already past: born and kindergarten are left out.
        assert!(find(&t, "child-0", "born").is_none());
        assert!(find(&t, "child-0", "school").is_none());
        // No childcare cost, so no "childcare ends".
        assert!(find(&t, "child-0", "childcare_end").is_none());
    }

    #[test]
    fn a_child_known_only_by_year_has_no_exact_date() {
        let mut h = household();
        h.children[0].birth_date = None;
        h.children[0].birth_year = 2027;
        let t = timeline(&h, today());
        let b = find(&t, "child-0", "born").unwrap();
        assert_eq!((b.year, b.date.clone()), (2027, None));
    }

    #[test]
    fn a_dependent_adult_gets_no_school_events() {
        let mut h = household();
        h.children[0].relationship = Some("dependent".into());
        let t = timeline(&h, today());
        assert!(t.iter().all(|e| e.who_id != "child-0"));
    }

    #[test]
    fn events_are_in_order_from_this_year() {
        let t = timeline(&household(), today());
        assert!(!t.is_empty());
        assert!(t.iter().all(|e| e.year >= 2026));
        assert!(t.windows(2).all(|w| w[0].year <= w[1].year));
    }
}
