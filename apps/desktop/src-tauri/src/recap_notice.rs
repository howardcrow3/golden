//! "Email me on Mondays": asks the High Turtle feedback service to email the person a plain
//! "your weekly recap is ready" notice. The recap itself is worked out on this computer
//! (`fin_app::recap`); the request carries only the email address and the week, signed with this
//! install's key like feedback. The service sends one confirmation email first (double opt-in),
//! and every notice has a stop link. Turning it on is listed on the Connections page and ends
//! Private mode, since the address leaves the computer.
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use fin_app::recap::RecapNotice;
use fin_app::App as Core;
use fin_license::feedback::{sign, APP_ID, FEEDBACK_URL};
use tauri::{AppHandle, Manager};

fn notice_url() -> String {
    FEEDBACK_URL.replace("/v1/feedback", "/v1/notice")
}

fn core(app: &AppHandle) -> std::sync::MutexGuard<'_, Core> {
    let state = app.state::<Mutex<Core>>();
    state.inner().lock().unwrap_or_else(|e| e.into_inner())
}

/// This week's Monday on this computer's calendar, which the service uses so each week gets one
/// notice whatever the time zone.
fn this_monday() -> NaiveDate {
    let d = chrono::Local::now().date_naive();
    d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Posts one signed request and returns the service's status word.
fn post(email: &str, action: &str) -> Result<String, String> {
    let body = serde_json::json!({
        "app": APP_ID,
        "email": email,
        "action": action,
        "kind": "weekly-recap",
        "week": this_monday().format("%Y-%m-%d").to_string(),
    })
    .to_string();
    let ts = chrono::Utc::now().timestamp();
    let (install, sig) = sign(&crate::feedback::install_key()?, ts, &body);
    let res = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?
        .post(notice_url())
        .header("content-type", "application/json")
        .header("x-ht-app", APP_ID)
        .header("x-ht-install", install)
        .header("x-ht-timestamp", ts.to_string())
        .header("x-ht-signature", sig)
        .body(body)
        .send()
        .map_err(|_| {
            "Couldn't reach the email service. Check your internet connection and try again."
                .to_string()
        })?;
    let code = res.status().as_u16();
    let v: serde_json::Value = res.json().unwrap_or_default();
    match code {
        200..=299 => Ok(v["status"].as_str().unwrap_or("").to_string()),
        429 => Err("Too many requests for now. Please try again later.".into()),
        400 => Err(v["error"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| "The email service refused the request.".into())),
        code => Err(format!(
            "The email service answered {code}. Please try again later."
        )),
    }
}

#[tauri::command]
pub fn recap_notice(app: AppHandle) -> Result<RecapNotice, String> {
    core(&app).recap_notice()
}

/// Turn the Monday email on (sends the confirmation email) or off (tells the service to forget
/// the address; the setting turns off even when the service can't be reached, and then no
/// notice is ever asked for).
#[tauri::command]
pub async fn set_recap_notice(
    app: AppHandle,
    on: bool,
    email: String,
) -> Result<RecapNotice, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if on {
            core(&app).set_recap_notice(true, &email)?;
            match post(email.trim(), "subscribe") {
                Ok(status) => {
                    if status == "confirmed" {
                        core(&app).recap_notice_confirmed()?;
                    }
                }
                Err(e) => {
                    // Not reached: leave it off so the page doesn't claim it is on.
                    core(&app).set_recap_notice(false, &email)?;
                    return Err(e);
                }
            }
        } else {
            let old = core(&app).recap_notice()?;
            core(&app).set_recap_notice(false, &old.email)?;
            if !old.email.is_empty() {
                if let Err(e) = post(&old.email, "stop") {
                    log::warn!(target: "recap", "could not tell the email service to stop: {e}");
                }
            }
        }
        core(&app).recap_notice()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sends this week's notice when one is due. Runs a couple of minutes after launch and then
/// hourly; development builds never send.
fn send_if_due(app: &AppHandle) {
    let due = core(app).recap_notice_due();
    let Ok(Some((email, week))) = due else { return };
    match post(&email, "send") {
        Ok(s) if s == "sent" || s == "already" => {
            if let Err(e) = core(app).recap_notice_sent(&week) {
                log::warn!(target: "recap", "could not save the notice week: {e}");
            }
        }
        // Not confirmed yet: try again later; the service sends nothing until it is.
        Ok(_) => {}
        Err(e) => log::info!(target: "recap", "Monday notice not sent yet: {e}"),
    }
}

pub fn start(app: &tauri::App) {
    if cfg!(debug_assertions) {
        return;
    }
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(120));
        loop {
            send_if_due(&handle);
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
