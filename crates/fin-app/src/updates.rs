//! In-app updates: which feed a copy of Golden reads, whether an update in that feed is offered
//! to this copy yet (staged rollout), and the person's "check automatically" choice.
//!
//! The desktop shell does the network work with the Tauri updater; everything that decides
//! something lives here so it can be tested. Feeds live at `<base>/<channel>/latest.json`
//! (see `services/updates`). A copy built from a version tag (0.2.0) reads the stable feed; a
//! nightly (0.3.0-561) reads the nightly feed, so a stable copy is never offered a nightly.
//!
//! Staged rollout: a feed may carry `"rollout": {"percent": 10, "paused": false}`. Each copy
//! draws a random number once and keeps it on this computer; it never leaves it. The copy is
//! offered the update when hash(number, version) falls in the first `percent` of 100 buckets,
//! so raising the percent only ever adds copies, and each release picks a different group.
use crate::App;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Remembered choice: "off" stops automatic checks. Anything else (or nothing) means on.
pub const AUTO_CHECK_KEY: &str = "updates_auto_check";
/// This copy's random rollout number (hex). Only used to decide rollout, never sent.
pub const SEED_KEY: &str = "updates_rollout_seed";
/// Hours between automatic checks while Golden is open. The feed is a small file on a CDN, so
/// checking hourly costs nothing and a release reaches copies left open all day the same morning.
pub const CHECK_EVERY_HOURS: u64 = 1;
/// Minutes before trying again after an automatic check that failed (offline, server unreachable,
/// or the network not up yet when Golden opened at login).
pub const RETRY_AFTER_MINUTES: u64 = 5;
/// Bringing Golden to the front checks again when the last check is at least this old, so
/// switching back to a copy that was open in the background finds a release made meanwhile.
pub const FOCUS_CHECK_MINUTES: u64 = 15;
/// Minutes between looks at the clock. Wall-clock time is compared, so a computer that slept
/// through a whole interval checks within this long of waking (a sleeping computer's monotonic
/// clock, which a plain sleep counts, may not move).
pub const TICK_MINUTES: u64 = 5;

/// When the next automatic check is due. The first check is due at once, so Golden checks the
/// moment it opens (it used to wait a minute, and someone who opened Golden to update it saw
/// nothing). Before this, a check that failed waited a full
/// `CHECK_EVERY_HOURS` and the wait was a monotonic sleep, so a laptop that slept a lot or opened
/// Golden before its network was up could go days without seeing a release.
#[derive(Debug, Default, Clone, Copy)]
pub struct CheckSchedule {
    last_try: Option<std::time::SystemTime>,
    last_failed: bool,
}

impl CheckSchedule {
    pub fn due(&self, now: std::time::SystemTime) -> bool {
        let Some(last) = self.last_try else {
            return true;
        };
        let wait = if self.last_failed {
            RETRY_AFTER_MINUTES * 60
        } else {
            CHECK_EVERY_HOURS * 3600
        };
        // A clock set back since the last check reads as "due", so a wrong clock never stops checks.
        now.duration_since(last)
            .map(|d| d.as_secs() >= wait)
            .unwrap_or(true)
    }

    /// Whether bringing Golden to the front should check now: never checked, the last check
    /// failed, or it is at least `FOCUS_CHECK_MINUTES` old.
    pub fn due_on_focus(&self, now: std::time::SystemTime) -> bool {
        let Some(last) = self.last_try else {
            return true;
        };
        if self.last_failed {
            return self.due(now);
        }
        now.duration_since(last)
            .map(|d| d.as_secs() >= FOCUS_CHECK_MINUTES * 60)
            .unwrap_or(true)
    }

    pub fn record(&mut self, now: std::time::SystemTime, ok: bool) {
        self.last_try = Some(now);
        self.last_failed = !ok;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Nightly,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Nightly => "nightly",
        }
    }
}

/// The channel a build belongs to, from its own version: a prerelease (0.3.0-561) is a nightly.
pub fn channel_for(version: &str) -> Channel {
    if version.trim().contains('-') {
        Channel::Nightly
    } else {
        Channel::Stable
    }
}

/// The feed address for a channel. `None` when the build has no update address (local builds).
pub fn feed_url(base: Option<&str>, channel: Channel) -> Option<String> {
    let base = base?.trim().trim_end_matches('/');
    if !base.starts_with("https://") || base.len() <= "https://".len() {
        return None;
    }
    Some(format!("{base}/{}/latest.json", channel.as_str()))
}

/// True when the build can check for updates at all: it was given both an update address and
/// the key that update packages must be signed with.
pub fn updates_built_in(base: Option<&str>, pubkey: Option<&str>) -> bool {
    feed_url(base, Channel::Stable).is_some() && pubkey.is_some_and(|k| !k.trim().is_empty())
}

/// Bucket 0..100 for this copy and this version.
pub fn rollout_bucket(seed: &str, version: &str) -> u8 {
    let mut h = Sha256::new();
    h.update(seed.as_bytes());
    h.update([0]);
    h.update(version.trim().as_bytes());
    let d = h.finalize();
    (u16::from_be_bytes([d[0], d[1]]) % 100) as u8
}

/// Whether the feed's update (raw feed JSON) is offered to this copy now. A feed without a
/// `rollout` block goes to everyone; `paused` stops it for everyone not already updated.
pub fn offered(feed: &serde_json::Value, seed: &str) -> bool {
    let Some(r) = feed.get("rollout") else {
        return true;
    };
    if r.get("paused").and_then(|p| p.as_bool()).unwrap_or(false) {
        return false;
    }
    let percent = r
        .get("percent")
        .and_then(|p| p.as_f64())
        .unwrap_or(100.0)
        .clamp(0.0, 100.0);
    if percent >= 100.0 {
        return true;
    }
    let version = feed.get("version").and_then(|v| v.as_str()).unwrap_or("");
    f64::from(rollout_bucket(seed, version)) < percent
}

/// Whether a check the person asked for ("Check for updates") offers the feed's update. It skips
/// the staged rollout, as someone asking wants the newest version, but a paused release is still
/// held back from everyone.
pub fn offered_on_request(feed: &serde_json::Value) -> bool {
    !feed
        .get("rollout")
        .and_then(|r| r.get("paused"))
        .and_then(|p| p.as_bool())
        .unwrap_or(false)
}

/// What the About page and update banner show about updates.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    /// False for builds without an update address (local and pull-request builds).
    pub available: bool,
    pub channel: Channel,
    pub auto_check: bool,
}

impl App {
    /// The person's update preferences for a build of `version`.
    pub fn update_settings(&self, version: &str, built_in: bool) -> Result<UpdateSettings, String> {
        let auto = self
            .db
            .get_setting(AUTO_CHECK_KEY)
            .map_err(|e| e.to_string())?;
        Ok(UpdateSettings {
            available: built_in,
            channel: channel_for(version),
            auto_check: auto.as_deref() != Some("off"),
        })
    }

    pub fn set_update_auto_check(&self, on: bool) -> Result<(), String> {
        self.db
            .set_setting(AUTO_CHECK_KEY, if on { "on" } else { "off" })
            .map_err(|e| e.to_string())
    }

    /// This copy's rollout number, made the first time it is needed.
    pub fn update_rollout_seed(&self) -> Result<String, String> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
        let fresh: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.db
            .set_setting_if_absent(SEED_KEY, &fresh)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(secs: u64) -> std::time::SystemTime {
        std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000 + secs)
    }

    #[test]
    fn first_automatic_check_is_due_at_once() {
        assert!(CheckSchedule::default().due(at(0)));
    }

    #[test]
    fn good_check_waits_the_full_interval() {
        let mut s = CheckSchedule::default();
        s.record(at(0), true);
        assert!(!s.due(at(CHECK_EVERY_HOURS * 3600 - 1)));
        assert!(s.due(at(CHECK_EVERY_HOURS * 3600)));
    }

    #[test]
    fn failed_check_is_retried_soon() {
        let mut s = CheckSchedule::default();
        s.record(at(0), false);
        assert!(!s.due(at(RETRY_AFTER_MINUTES * 60 - 1)));
        assert!(s.due(at(RETRY_AFTER_MINUTES * 60)));
        s.record(at(RETRY_AFTER_MINUTES * 60), true);
        assert!(!s.due(at(RETRY_AFTER_MINUTES * 120)));
    }

    #[test]
    fn a_release_reaches_a_copy_left_open_within_the_hour() {
        let mut s = CheckSchedule::default();
        s.record(at(0), true);
        assert!(s.due(at(3600)));
    }

    #[test]
    fn coming_to_the_front_checks_when_the_last_check_is_old() {
        let s = CheckSchedule::default();
        assert!(s.due_on_focus(at(0)));
        let mut s = CheckSchedule::default();
        s.record(at(0), true);
        assert!(!s.due_on_focus(at(FOCUS_CHECK_MINUTES * 60 - 1)));
        assert!(s.due_on_focus(at(FOCUS_CHECK_MINUTES * 60)));
        // A failed check still waits its retry time, so flicking between windows offline
        // doesn't hammer the server.
        let mut s = CheckSchedule::default();
        s.record(at(0), false);
        assert!(!s.due_on_focus(at(RETRY_AFTER_MINUTES * 60 - 1)));
        assert!(s.due_on_focus(at(RETRY_AFTER_MINUTES * 60)));
    }

    #[test]
    fn computer_that_slept_checks_on_waking() {
        let mut s = CheckSchedule::default();
        s.record(at(0), true);
        assert!(s.due(at(3 * 24 * 3600)));
    }

    #[test]
    fn clock_set_back_does_not_stop_checks() {
        let mut s = CheckSchedule::default();
        s.record(at(10 * 3600), true);
        assert!(s.due(at(0)));
    }

    #[test]
    fn prerelease_builds_are_nightly() {
        assert_eq!(channel_for("0.2.0"), Channel::Stable);
        assert_eq!(channel_for("0.3.0-561"), Channel::Nightly);
        assert_eq!(channel_for(" 1.0.0 "), Channel::Stable);
    }

    #[test]
    fn feed_urls_per_channel() {
        let base = Some("https://updates.turtlebox.studio/golden/");
        assert_eq!(
            feed_url(base, Channel::Stable).as_deref(),
            Some("https://updates.turtlebox.studio/golden/stable/latest.json")
        );
        assert_eq!(
            feed_url(base, Channel::Nightly).as_deref(),
            Some("https://updates.turtlebox.studio/golden/nightly/latest.json")
        );
        // Plain http, empty and missing addresses never make a feed.
        assert_eq!(feed_url(Some("http://x/golden"), Channel::Stable), None);
        assert_eq!(feed_url(Some(""), Channel::Stable), None);
        assert_eq!(feed_url(Some("https://"), Channel::Stable), None);
        assert_eq!(feed_url(None, Channel::Stable), None);
    }

    #[test]
    fn updates_need_an_address_and_a_key() {
        let base = Some("https://updates.turtlebox.studio/golden");
        assert!(updates_built_in(base, Some("dW50cnVzdGVk")));
        assert!(!updates_built_in(base, Some("  ")));
        assert!(!updates_built_in(base, None));
        assert!(!updates_built_in(None, Some("dW50cnVzdGVk")));
    }

    #[test]
    fn a_feed_without_rollout_goes_to_everyone() {
        assert!(offered(&json!({"version": "0.2.0"}), "abc"));
        assert!(offered(
            &json!({"version": "0.2.0", "rollout": {"percent": 100}}),
            "abc"
        ));
    }

    #[test]
    fn paused_and_zero_percent_go_to_no_one() {
        for seed in ["a", "b", "c", "d"] {
            assert!(!offered(
                &json!({"version": "0.2.0", "rollout": {"percent": 100, "paused": true}}),
                seed
            ));
            assert!(!offered(
                &json!({"version": "0.2.0", "rollout": {"percent": 0}}),
                seed
            ));
        }
    }

    #[test]
    fn asking_skips_the_rollout_but_not_a_pause() {
        assert!(offered_on_request(
            &json!({"version": "0.2.0", "rollout": {"percent": 0}})
        ));
        assert!(offered_on_request(&json!({"version": "0.2.0"})));
        assert!(!offered_on_request(
            &json!({"version": "0.2.0", "rollout": {"percent": 100, "paused": true}})
        ));
    }

    #[test]
    fn rollout_reaches_about_the_percent_and_only_grows() {
        let seeds: Vec<String> = (0..4000).map(|i| format!("seed-{i}")).collect();
        let reached = |p: u32| {
            seeds
                .iter()
                .filter(|s| offered(&json!({"version": "0.2.0", "rollout": {"percent": p}}), s))
                .count()
        };
        let ten = reached(10);
        assert!((300..=500).contains(&ten), "10% reached {ten} of 4000");
        // Everyone in the 10% group is still in the 50% group.
        for s in &seeds {
            let v = json!({"version": "0.2.0", "rollout": {"percent": 10}});
            if offered(&v, s) {
                assert!(offered(
                    &json!({"version": "0.2.0", "rollout": {"percent": 50}}),
                    s
                ));
            }
        }
        assert!(reached(50) > ten);
    }

    #[test]
    fn each_release_picks_a_different_early_group() {
        let a: Vec<u8> = (0..50)
            .map(|i| rollout_bucket(&format!("s{i}"), "0.2.0"))
            .collect();
        let b: Vec<u8> = (0..50)
            .map(|i| rollout_bucket(&format!("s{i}"), "0.3.0"))
            .collect();
        assert_ne!(a, b);
        assert_eq!(
            rollout_bucket("s1", "0.2.0"),
            rollout_bucket("s1", " 0.2.0 ")
        );
    }

    #[test]
    fn settings_default_on_and_remember_off() {
        let app = App::new(fin_db::Db::open_in_memory().unwrap());
        let s = app.update_settings("0.2.0", true).unwrap();
        assert!(s.auto_check && s.available);
        assert_eq!(s.channel, Channel::Stable);
        app.set_update_auto_check(false).unwrap();
        assert!(!app.update_settings("0.2.0", true).unwrap().auto_check);
        app.set_update_auto_check(true).unwrap();
        assert!(app.update_settings("0.2.0", true).unwrap().auto_check);
        assert!(!app.update_settings("0.2.0", false).unwrap().available);
    }

    #[test]
    fn the_rollout_seed_is_made_once_and_kept() {
        let app = App::new(fin_db::Db::open_in_memory().unwrap());
        let a = app.update_rollout_seed().unwrap();
        let b = app.update_rollout_seed().unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 32);
    }
}
