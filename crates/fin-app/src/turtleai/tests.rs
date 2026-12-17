use super::*;
use ed25519_dalek::SigningKey;
use fin_core::NaiveDate;
use fin_license::{issue, LicensePayload, APP_MAJOR};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// The local model: answers "local:<prompt>".
struct Local;
impl Completer for Local {
    fn complete(&self, prompt: &str) -> Result<String, String> {
        Ok(format!("local:{prompt}"))
    }
}

/// The cloud: answers from a script and remembers what it was sent.
#[derive(Default)]
struct FakeCloud {
    replies: Mutex<Vec<Result<CloudReply, CloudFailure>>>,
    seen: Mutex<Vec<(String, String, String)>>,
}

impl FakeCloud {
    fn answering(replies: Vec<Result<CloudReply, CloudFailure>>) -> Arc<FakeCloud> {
        Arc::new(FakeCloud {
            replies: Mutex::new(replies),
            seen: Mutex::new(vec![]),
        })
    }
    fn calls(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

impl CloudBackend for FakeCloud {
    fn complete_task(
        &self,
        licence: &str,
        task: &str,
        prompt: &str,
    ) -> Result<CloudReply, CloudFailure> {
        self.seen
            .lock()
            .unwrap()
            .push((licence.into(), task.into(), prompt.into()));
        let mut r = self.replies.lock().unwrap();
        if r.is_empty() {
            return Err(fail("OFFLINE"));
        }
        r.remove(0)
    }
}

fn ok(text: &str, used: u32) -> Result<CloudReply, CloudFailure> {
    Ok(CloudReply {
        text: text.into(),
        credits_spent: 1,
        credits_used: Some(used),
        credits_limit: Some(1000),
        usage: CloudUsage {
            model: "haiku".into(),
            input_tokens: 80,
            output_tokens: 20,
            cost_micros: Some(18),
        },
    })
}

fn fail(code: &str) -> CloudFailure {
    CloudFailure {
        code: code.into(),
        message: format!("{code} happened"),
        resets_at: (code == "CREDITS").then(|| "2999-12-01T00:00:00Z".into()),
        credits_spent: 0,
        usage: Box::default(),
    }
}

fn licensed(cloud: Arc<FakeCloud>) -> App {
    let sk = SigningKey::from_bytes(&[7; 32]);
    let mut app = App::in_memory()
        .unwrap()
        .with_public_key(Some(sk.verifying_key()))
        .with_clock(|| d(2026, 11, 28));
    let token = issue(
        &sk,
        &LicensePayload {
            product: "golden".into(),
            major: APP_MAJOR,
            issued: d(2026, 11, 1),
            plaid_until: Some(d(2026, 12, 28)),
            buyer: "ctm_1".into(),
            core: None,
        },
    );
    app.activate_license(&token, d(2026, 11, 28)).unwrap();
    app.set_embedded_model(Some(Arc::new(Local)));
    app.set_cloud_backend(Some(cloud));
    app
}

fn cloud_on(app: &mut App, features: &[(&str, &str)]) {
    app.set_ai_settings(&AiSettingsInput {
        mode: "cloud".into(),
        features: features
            .iter()
            .map(|(f, e)| FeatureEngine {
                feature: f.to_string(),
                engine: e.to_string(),
            })
            .collect(),
        consent: true,
        minimize: None,
    })
    .unwrap();
}

fn ask(app: &App, task: &str, prompt: &str) -> Result<String, String> {
    app.ai
        .as_ref()
        .expect("some model")
        .complete_task(task, prompt)
}

#[test]
fn nothing_is_chosen_at_first_and_the_local_model_is_used() {
    let cloud = FakeCloud::answering(vec![ok("cloud", 1)]);
    let mut app = licensed(cloud.clone());
    app.set_embedded_model(None);
    assert_eq!(app.ai_settings().unwrap().mode, "", "asked at first run");
    app.set_embedded_model(Some(Arc::new(Local)));
    let s = app.ai_settings().unwrap();
    assert_eq!(
        s.mode, "local",
        "someone with a model already has their answer"
    );
    assert!(!s.consented);
    assert!(s.minimize);
    assert_eq!(ask(&app, "whatif", "q").unwrap(), "local:q");
    assert_eq!(cloud.calls(), 0);
    assert!(app.connections().unwrap().private);
}

#[test]
fn cloud_needs_consent_the_first_time() {
    let mut app = licensed(FakeCloud::answering(vec![]));
    let e = app
        .set_ai_settings(&AiSettingsInput {
            mode: "cloud".into(),
            features: vec![],
            consent: false,
            minimize: None,
        })
        .unwrap_err();
    assert!(e.contains("OK"));
    assert_eq!(app.ai_settings().unwrap().mode, "local", "cloud stays off");
    cloud_on(&mut app, &[]);
    let s = app.ai_settings().unwrap();
    assert_eq!(s.mode, "cloud");
    assert!(s.consented);
    // Once agreed, switching back and forth needs no new OK.
    for mode in ["local", "cloud"] {
        app.set_ai_settings(&AiSettingsInput {
            mode: mode.into(),
            features: vec![],
            consent: false,
            minimize: None,
        })
        .unwrap();
    }
}

#[test]
fn each_feature_goes_where_its_switch_says() {
    let cloud = FakeCloud::answering(vec![ok("{\"from\":\"cloud\"}", 10)]);
    let mut app = licensed(cloud.clone());
    cloud_on(&mut app, &[("assistant", "cloud"), ("categorize", "local")]);
    assert_eq!(ask(&app, "categorize", "c").unwrap(), "local:c");
    assert_eq!(ask(&app, "ask_route", "q").unwrap(), "{\"from\":\"cloud\"}");
    let seen = cloud.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].1, "ask_route");
    assert!(!seen[0].0.is_empty(), "signs in with the licence");
    let c = app.connections().unwrap();
    assert!(!c.private);
    assert!(c
        .items
        .iter()
        .any(|i| i.name == "Turtle AI cloud" && i.in_use));
}

#[test]
fn categorizing_starts_on_this_computer() {
    let app = licensed(FakeCloud::answering(vec![]));
    let s = app.ai_settings().unwrap();
    let engine = |f: &str| {
        s.features
            .iter()
            .find(|x| x.feature == f)
            .unwrap()
            .engine
            .clone()
    };
    assert_eq!(engine("assistant"), "cloud");
    assert_eq!(engine("categorize"), "local");
    assert_eq!(engine("explain"), "cloud");
}

#[test]
fn every_cloud_failure_falls_back_to_this_computer_and_says_so() {
    for code in [
        "OFFLINE",
        "RATE",
        "PAUSED",
        "NO_PLAN",
        "LICENCE",
        "TOO_LARGE",
        "REFUSED",
    ] {
        let cloud = FakeCloud::answering(vec![Err(fail(code))]);
        let mut app = licensed(cloud.clone());
        cloud_on(&mut app, &[]);
        assert_eq!(ask(&app, "whatif", "q").unwrap(), "local:q", "{code}");
        let n = app.ai_notice().expect("a notice");
        assert!(n.message.contains("this computer"), "{code}: {}", n.message);
    }
}

#[test]
fn used_up_credits_keep_ai_on_this_computer_until_they_reset() {
    let cloud = FakeCloud::answering(vec![Err(fail("CREDITS")), ok("cloud", 1)]);
    let mut app = licensed(cloud.clone());
    cloud_on(&mut app, &[]);
    assert_eq!(ask(&app, "whatif", "q").unwrap(), "local:q");
    assert_eq!(ask(&app, "whatif", "q").unwrap(), "local:q");
    assert_eq!(cloud.calls(), 1, "not tried again before the reset");
    let n = app.ai_notice().unwrap();
    assert_eq!(n.kind, "credits_used_up");
    assert!(n.message.contains("1 Dec"), "{}", n.message);
}

#[test]
fn without_a_local_model_a_cloud_failure_is_an_error_the_feature_can_handle() {
    let cloud = FakeCloud::answering(vec![Err(fail("OFFLINE"))]);
    let mut app = licensed(cloud);
    app.set_embedded_model(None);
    cloud_on(&mut app, &[]);
    assert!(ask(&app, "whatif", "q").is_err());
    assert_eq!(app.ai_notice().unwrap().kind, "no_local");
}

#[test]
fn eighty_percent_of_credits_brings_a_warning() {
    let cloud = FakeCloud::answering(vec![ok("a", 799), ok("b", 800)]);
    let mut app = licensed(cloud);
    cloud_on(&mut app, &[]);
    ask(&app, "whatif", "q").unwrap();
    assert_eq!(app.ai_notice(), None);
    ask(&app, "whatif", "q").unwrap();
    let n = app.ai_notice().unwrap();
    assert_eq!(n.kind, "credits_low");
    assert!(n.message.contains("800 of 1,000"));
}

#[test]
fn off_means_no_model_at_all() {
    let mut app = licensed(FakeCloud::answering(vec![]));
    app.set_ai_settings(&AiSettingsInput {
        mode: "off".into(),
        features: vec![],
        consent: false,
        minimize: None,
    })
    .unwrap();
    assert!(app.ai.is_none());
}

#[test]
fn without_a_licence_cloud_is_skipped() {
    let cloud = FakeCloud::answering(vec![ok("cloud", 1)]);
    let mut app = App::in_memory().unwrap();
    app.set_embedded_model(Some(Arc::new(Local)));
    app.set_cloud_backend(Some(cloud.clone()));
    cloud_on(&mut app, &[]);
    assert_eq!(ask(&app, "whatif", "q").unwrap(), "local:q");
    assert_eq!(cloud.calls(), 0);
    assert_eq!(app.ai_notice().unwrap().kind, "licence");
}

#[test]
fn names_emails_and_phone_numbers_stay_out_of_the_cloud() {
    let cloud = FakeCloud::answering(vec![ok("{\"text\":\"Person A can retire at 60.\"}", 1)]);
    let mut app = licensed(cloud.clone());
    let mut h = app.household().unwrap();
    h.people[0].name = "Morgan".into();
    app.save_household(&h).unwrap();
    cloud_on(&mut app, &[]);
    let reply = ask(&app, "explain", "Can Morgan retire? Mail morgan@example.com or call 425-555-0100. Card 4111111111111111. We spend $120,000.").unwrap();
    assert_eq!(reply, "{\"text\":\"Morgan can retire at 60.\"}");
    let sent = cloud.seen.lock().unwrap()[0].2.clone();
    assert!(!sent.to_lowercase().contains("morgan"), "{sent}");
    assert!(sent.contains("Person A"));
    assert!(sent.contains("[email]") && !sent.contains("example.com"));
    assert!(
        !sent.contains("555-0100") && !sent.contains("4111111111111111"),
        "{sent}"
    );
    assert!(sent.contains("$120,000"), "money is left alone: {sent}");
}

#[test]
fn keeping_details_out_can_be_turned_off() {
    let cloud = FakeCloud::answering(vec![ok("x", 1)]);
    let mut app = licensed(cloud.clone());
    app.set_ai_settings(&AiSettingsInput {
        mode: "cloud".into(),
        features: vec![],
        consent: true,
        minimize: Some(false),
    })
    .unwrap();
    ask(&app, "whatif", "call 425-555-0100").unwrap();
    assert_eq!(cloud.seen.lock().unwrap()[0].2, "call 425-555-0100");
}

#[test]
fn the_activity_log_says_where_each_answer_came_from() {
    let cloud = FakeCloud::answering(vec![ok("x", 1)]);
    let mut app = licensed(cloud);
    cloud_on(&mut app, &[("categorize", "local")]);
    ask(&app, "whatif", "q").unwrap();
    ask(&app, "categorize", "c").unwrap();
    let log = app.ai_activity();
    assert_eq!(log[0].engine, "local");
    assert_eq!(log[1].engine, "cloud");
    assert_eq!(log[1].credits, Some(1));
}

#[test]
fn minimize_leaves_ordinary_text_alone() {
    let (t, _) = minimize(
        "Retire at 62 in 2031, spending 90000 a year.",
        &["Al".into()],
    );
    assert_eq!(t, "Retire at 62 in 2031, spending 90000 a year.");
}

#[test]
fn card_and_account_numbers_in_groups_never_go_to_the_cloud() {
    for (prompt, want) in [
        (
            "Paid with 4111 1111 1111 1111 yesterday",
            "Paid with [number] yesterday",
        ),
        ("Account 1234-5678-9012.", "Account [number]."),
        ("Amex 3782 822463 10005", "Amex [number]"),
        ("Card 4111111111111111", "Card [number]"),
    ] {
        assert_eq!(minimize(prompt, &[]).0, want, "{prompt}");
    }
    // Money, dates and years are left alone.
    let plain = "Spent $1,234.56 on 12/05/2026, and 2026-12-05 to 2027 1 15.";
    assert_eq!(minimize(plain, &[]).0, plain);
}

#[test]
fn names_come_back_exactly_as_written() {
    let names = vec!["Sam Lee".to_string(), "Will".to_string()];
    let prompt = "Sam Lee and Sam's plan; Samuel is someone else. Account: Lee Joint Savings. Prices will rise, Will says.";
    let (t, map) = minimize(prompt, &names);
    assert!(!t.contains("Sam") || t.contains("Samuel"), "{t}");
    assert!(
        t.contains("Lee Joint Savings"),
        "a surname alone is left: {t}"
    );
    assert!(!t.to_lowercase().contains("will"), "{t}");
    assert!(!t.contains("Will says"), "{t}");
    // The model echoes everything back: it must restore to the original, byte for byte.
    assert_eq!(restore(&t, &map), prompt);
}

#[test]
fn odd_characters_do_not_misalign_the_masking() {
    let names = vec!["Al".to_string()];
    let prompt = "İstanbul Cafe, Albertsons, AL and Al paid. \u{212A}elvin";
    let (t, map) = minimize(prompt, &names);
    assert!(t.contains("Albertsons"), "{t}");
    assert!(!t.contains(" Al paid"), "{t}");
    assert_eq!(restore(&t, &map), prompt);
}

#[test]
fn a_reset_date_with_an_offset_is_read_as_a_moment() {
    let s = RouterShared::default();
    // 2026-12-01T00:00:00-05:00 is 05:00 UTC.
    let reset = chrono::DateTime::parse_from_rfc3339("2026-12-01T05:00:00Z")
        .unwrap()
        .timestamp();
    s.pause_until(Some("2026-12-01T00:00:00-05:00"), reset - 7200);
    assert!(s.paused(reset - 60));
    assert!(!s.paused(reset + 1));
    // No date, or nonsense: an hour.
    s.pause_until(Some(""), 1000);
    assert!(s.paused(1000 + 3599));
    assert!(!s.paused(1000 + 3601));
}

#[test]
fn each_failure_gets_its_own_words() {
    for (code, kind) in [
        ("RATE", "busy"),
        ("PAUSED", "paused"),
        ("TOO_LARGE", "too_large"),
        ("INVALID", "bad_answer"),
        ("OFFLINE", "unreachable"),
    ] {
        let cloud = FakeCloud::answering(vec![Err(fail(code))]);
        let mut app = licensed(cloud);
        cloud_on(&mut app, &[]);
        ask(&app, "whatif", "q").unwrap();
        assert_eq!(app.ai_notice().unwrap().kind, kind, "{code}");
    }
}

#[test]
fn credits_spent_on_a_failed_run_are_logged() {
    let mut f = fail("INVALID");
    f.credits_spent = 2;
    let mut app = licensed(FakeCloud::answering(vec![Err(f)]));
    cloud_on(&mut app, &[]);
    ask(&app, "whatif", "q").unwrap();
    let log = app.ai_activity();
    let cloud_run = log.iter().find(|e| e.engine == "cloud").unwrap();
    assert_eq!(cloud_run.credits, Some(2));
}

#[test]
fn a_prompt_too_big_for_the_service_stays_here() {
    let cloud = FakeCloud::answering(vec![ok("x", 1)]);
    let mut app = licensed(cloud.clone());
    cloud_on(&mut app, &[]);
    let big = "x".repeat(MAX_CLOUD_PROMPT_BYTES + 1);
    assert!(ask(&app, "whatif", &big).unwrap().starts_with("local:"));
    assert_eq!(cloud.calls(), 0);
    assert_eq!(app.ai_notice().unwrap().kind, "too_large");
}

#[test]
fn a_huge_credit_limit_does_not_overflow() {
    let cloud = FakeCloud::answering(vec![Ok(CloudReply {
        text: "x".into(),
        credits_spent: 1,
        credits_used: Some(4_000_000_000),
        credits_limit: Some(4_100_000_000),
        ..Default::default()
    })]);
    let mut app = licensed(cloud);
    cloud_on(&mut app, &[]);
    ask(&app, "whatif", "q").unwrap();
    assert_eq!(app.ai_notice().unwrap().kind, "credits_low");
}

#[test]
fn tasks_map_to_features() {
    assert_eq!(feature_of("ask_route"), "assistant");
    assert_eq!(feature_of("name_statement"), "categorize");
    assert_eq!(feature_of("suggest_assumptions"), "explain");
}

#[test]
fn names_from_a_restored_backup_stay_out_of_the_cloud() {
    let src = App::in_memory().unwrap();
    let mut h = src.household().unwrap();
    h.people[0].name = "Morgan".into();
    src.save_household(&h).unwrap();
    let backup = src.backup_json().unwrap();

    let cloud = FakeCloud::answering(vec![ok("{\"text\":\"ok\"}", 1)]);
    let mut app = licensed(cloud.clone());
    cloud_on(&mut app, &[]);
    app.restore_backup(&backup).unwrap();
    ask(&app, "explain", "Can Morgan retire?").unwrap();
    let sent = cloud.seen.lock().unwrap()[0].2.clone();
    assert!(!sent.to_lowercase().contains("morgan"), "{sent}");
    assert!(sent.contains("Person A"), "{sent}");
}

#[test]
fn cloud_and_local_runs_are_saved_to_the_usage_log() {
    let cloud = FakeCloud::answering(vec![ok("{\"a\":1}", 5), Err(fail("RATE"))]);
    let mut app = licensed(cloud);
    cloud_on(&mut app, &[]);
    ask(&app, "whatif", "first").unwrap();
    // The cloud is busy, so the second runs on this computer.
    let _ = ask(&app, "whatif", "second");
    let u = app.ai_usage(30).unwrap();
    assert!(!u.private_mode, "cloud is on");
    assert_eq!(u.ai_mode, "cloud");
    let cloud_ok = u
        .recent
        .iter()
        .find(|c| c.engine == "cloud" && c.ok)
        .expect("the cloud answer is logged");
    assert_eq!(
        (
            cloud_ok.model.as_str(),
            cloud_ok.input_tokens,
            cloud_ok.output_tokens
        ),
        ("haiku", 80, 20)
    );
    assert_eq!(
        (
            cloud_ok.cost_micros,
            cloud_ok.credits,
            cloud_ok.tokens_estimated
        ),
        (Some(18), Some(1), false)
    );
    assert_eq!(cloud_ok.feature, "assistant");
    let busy = u
        .recent
        .iter()
        .find(|c| c.engine == "cloud" && !c.ok)
        .unwrap();
    assert_eq!(busy.error_code.as_deref(), Some("RATE"));
    assert_eq!(
        (busy.input_tokens, busy.output_tokens),
        (0, 0),
        "no answer used no tokens"
    );
    // The local fallback is logged too (totals by day are covered in tests/ai_usage.rs; this
    // app's clock is fixed in November).
    assert!(u.recent.iter().any(|c| c.engine == "local"));
    // Nothing is held back once read.
    assert!(!app.ai_usage_pending());
}
