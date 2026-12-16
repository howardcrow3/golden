//! Company logos (opt-in): plain HTTPS GETs to each company's own site for its icon. The rules
//! (off by default, only brands in the directory, what is kept) are in `fin_app::company_logos`.
use std::io::Read;
use std::sync::Mutex;

use fin_app::company_logos::{fetch_icons, CompanyLogo, IconFetch};
use fin_app::App as Core;
use tauri::Manager;

struct Web(reqwest::blocking::Client);

impl IconFetch for Web {
    fn get(&self, url: &str, limit: usize) -> Result<(u16, String, Vec<u8>), String> {
        let resp = self.0.get(url).send().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let ctype = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let mut body = vec![];
        resp.take(limit as u64)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        Ok((status, ctype, body))
    }
}

fn lock<'a>(
    s: &'a tauri::State<'_, Mutex<Core>>,
) -> Result<std::sync::MutexGuard<'a, Core>, String> {
    Ok(s.lock().unwrap_or_else(|e| e.into_inner()))
}

#[tauri::command]
pub fn company_logos_on(state: tauri::State<'_, Mutex<Core>>) -> Result<bool, String> {
    lock(&state)?.company_logos_on()
}

#[tauri::command]
pub fn set_company_logos(state: tauri::State<'_, Mutex<Core>>, on: bool) -> Result<(), String> {
    lock(&state)?.set_company_logos(on)
}

#[tauri::command]
pub fn company_logo_images(
    state: tauri::State<'_, Mutex<Core>>,
) -> Result<Vec<CompanyLogo>, String> {
    lock(&state)?.company_logo_images()
}

/// Fetch icons for the companies the screen is showing. The database is only held to pick
/// which to ask and to keep what came back, never while waiting on a website.
#[tauri::command]
pub async fn download_company_logos(
    app: tauri::AppHandle,
    keys: Vec<String>,
) -> Result<Vec<CompanyLogo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let wanted = lock(&state)?.company_logos_due(&keys)?;
        if wanted.is_empty() {
            return Ok(vec![]);
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .user_agent("Mozilla/5.0 (compatible; Golden)")
            .redirect(reqwest::redirect::Policy::custom(|a| {
                // Follow only HTTPS redirects, a few at most.
                if a.url().scheme() != "https" || a.previous().len() > 4 {
                    a.stop()
                } else {
                    a.follow()
                }
            }))
            .build()
            .map_err(|e| e.to_string())?;
        let found = fetch_icons(&Web(client), &wanted);
        lock(&state)?.keep_company_logos(&found)?;
        Ok(found)
    })
    .await
    .map_err(|e| e.to_string())?
}
