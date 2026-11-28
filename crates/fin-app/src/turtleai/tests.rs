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
    })
}

fn fail(code: &str) -> CloudFailure {
    CloudFailure {
        code: code.into(),
        message: format!("{code} happened"),
        resets_at: (code == "CREDITS").then(|| "2999-12-01T00:00:00Z".into()),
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
    let app = licensed(cloud.clone());
    let s = app.ai_settings().unwrap();
    assert_eq!(s.mode, "");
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
    assert_eq!(app.ai_settings().unwrap().mode, "");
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
    let reply = ask(&app, "explain", "Can morgan retire? Mail morgan@example.com or call 425-555-0100. Card 4111111111111111. We spend $120,000.").unwrap();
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
    let (t, map) = minimize(
        "Retire at 62 in 2031, spending 90000 a year.",
        &["Al".into()],
    );
    assert_eq!(t, "Retire at 62 in 2031, spending 90000 a year.");
    assert_eq!(map.len(), 1);
    let (t, _) = minimize(
        "Sam Lee and Sam's plan; Samuel is someone else",
        &["Sam Lee".into()],
    );
    assert_eq!(t, "Person A and Person A's plan; Samuel is someone else");
}

#[test]
fn tasks_map_to_features() {
    assert_eq!(feature_of("ask_route"), "assistant");
    assert_eq!(feature_of("name_statement"), "categorize");
    assert_eq!(feature_of("suggest_assumptions"), "explain");
}
