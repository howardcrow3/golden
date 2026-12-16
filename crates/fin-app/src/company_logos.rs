//! Company logos (opt-in). Off by default: Golden draws each company's initial in its brand
//! colour without going online. Turned on, Golden asks each company's own website for its icon
//! (the one a browser shows in its tab), only for companies that appear in your accounts, bills
//! and transactions, and keeps the pictures on this computer. Nothing about you is sent, but
//! each request shows your internet address to that company's site, so turning it on ends
//! Private mode and it is listed on Connections.
use crate::App;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SETTING: &str = "logos.download";
const IMAGES: &str = "logos.images";
const TRIED: &str = "logos.tried";
/// A company whose site gave no usable icon is asked again after this many days.
const RETRY_DAYS: i64 = 30;
/// At most this many companies are asked per call, so one screen never sets off a flood.
const BATCH: usize = 12;
const MAX_ICON: usize = 300_000;
const MAX_PAGE: usize = 1_500_000;

/// The brand directory the app draws from (`apps/desktop/src/lib/brands.json`).
const BRANDS_JSON: &str = include_str!("../../../apps/desktop/src/lib/brands.json");

#[derive(Debug, Deserialize)]
struct Brand {
    key: String,
    domain: String,
}

fn domain_for(key: &str) -> Option<String> {
    let brands: Vec<Brand> = serde_json::from_str(BRANDS_JSON).ok()?;
    brands.into_iter().find(|b| b.key == key).map(|b| b.domain)
}

/// How Golden reaches a website (plain HTTPS GET in the app; canned answers in tests).
pub trait IconFetch {
    /// Status, content type and body (cut off after `limit` bytes).
    fn get(&self, url: &str, limit: usize) -> Result<(u16, String, Vec<u8>), String>;
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CompanyLogo {
    pub key: String,
    /// A `data:` address for the picture.
    pub image: String,
}

impl App {
    pub fn company_logos_on(&self) -> Result<bool, String> {
        Ok(self
            .db
            .get_setting(SETTING)
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some("on"))
    }

    /// Turn Company logos on or off. Turning it off also deletes the pictures already kept.
    pub fn set_company_logos(&self, on: bool) -> Result<(), String> {
        self.require_edit()?;
        if on {
            self.db
                .set_setting(SETTING, "on")
                .map_err(|e| e.to_string())
        } else {
            for k in [SETTING, IMAGES, TRIED] {
                self.db.delete_setting(k).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }

    fn logo_map(&self, key: &str) -> Result<BTreeMap<String, String>, String> {
        Ok(match self.db.get_setting(key).map_err(|e| e.to_string())? {
            Some(s) => serde_json::from_str(&s).unwrap_or_default(),
            None => BTreeMap::new(),
        })
    }

    /// The pictures kept so far (none while Company logos is off).
    pub fn company_logo_images(&self) -> Result<Vec<CompanyLogo>, String> {
        if !self.company_logos_on()? {
            return Ok(vec![]);
        }
        Ok(self
            .logo_map(IMAGES)?
            .into_iter()
            .map(|(key, image)| CompanyLogo { key, image })
            .collect())
    }

    /// Fetch icons for these companies (keys from the brand directory) that aren't kept yet.
    /// Does nothing while Company logos is off. Returns the pictures it added. Holds `self` the
    /// whole time; the app uses the three steps below instead, so the network wait holds nothing.
    pub fn download_company_logos(
        &self,
        fetch: &dyn IconFetch,
        keys: &[String],
    ) -> Result<Vec<CompanyLogo>, String> {
        let wanted = self.company_logos_due(keys)?;
        let found = fetch_icons(fetch, &wanted);
        self.keep_company_logos(&found)?;
        Ok(found)
    }

    /// Step 1: which of these companies to ask now, with their sites. Notes today as their try
    /// day, so a site with no icon is left alone for a month. Empty while Company logos is off.
    pub fn company_logos_due(&self, keys: &[String]) -> Result<Vec<(String, String)>, String> {
        if !self.company_logos_on()? {
            return Ok(vec![]);
        }
        let today = (self.clock)();
        let images = self.logo_map(IMAGES)?;
        let mut tried = self.logo_map(TRIED)?;
        let due = |k: &String| match tried
            .get(k)
            .and_then(|d| d.parse::<fin_core::NaiveDate>().ok())
        {
            Some(d) => (today - d).num_days() >= RETRY_DAYS,
            None => true,
        };
        let mut wanted: Vec<String> = keys
            .iter()
            .filter(|k| !images.contains_key(*k) && due(k))
            .cloned()
            .collect();
        wanted.sort();
        wanted.dedup();
        let out: Vec<(String, String)> = wanted
            .into_iter()
            .filter_map(|k| domain_for(&k).map(|d| (k, d)))
            .take(BATCH)
            .collect();
        for (k, _) in &out {
            tried.insert(k.clone(), today.to_string());
        }
        self.save_logo_map(TRIED, &tried)?;
        Ok(out)
    }

    /// Step 3: keep what was found (dropped if Company logos was turned off meanwhile).
    pub fn keep_company_logos(&self, found: &[CompanyLogo]) -> Result<(), String> {
        if found.is_empty() || !self.company_logos_on()? {
            return Ok(());
        }
        let mut images = self.logo_map(IMAGES)?;
        for l in found {
            images.insert(l.key.clone(), l.image.clone());
        }
        self.save_logo_map(IMAGES, &images)
    }

    fn save_logo_map(&self, key: &str, m: &BTreeMap<String, String>) -> Result<(), String> {
        let s = serde_json::to_string(m).map_err(|e| e.to_string())?;
        self.db.set_setting(key, &s).map_err(|e| e.to_string())
    }
}

/// Step 2, with nothing held: ask each site for its icon.
pub fn fetch_icons(fetch: &dyn IconFetch, wanted: &[(String, String)]) -> Vec<CompanyLogo> {
    wanted
        .iter()
        .filter_map(|(key, domain)| {
            icon_for(fetch, domain).map(|image| CompanyLogo {
                key: key.clone(),
                image,
            })
        })
        .collect()
}

/// The best icon a site offers: the icons its home page lists (largest first, Apple's touch
/// icon preferred), then the usual addresses. Only real pictures are kept.
fn icon_for(fetch: &dyn IconFetch, domain: &str) -> Option<String> {
    let home = format!("https://{domain}/");
    let mut candidates = vec![];
    if let Ok((200, _, body)) = fetch.get(&home, MAX_PAGE) {
        candidates = icon_links(&String::from_utf8_lossy(&body), &home);
    }
    candidates.push(format!("https://{domain}/apple-touch-icon.png"));
    candidates.push(format!("https://{domain}/favicon.ico"));
    candidates.dedup();
    candidates.into_iter().take(6).find_map(|url| {
        let (status, ctype, body) = fetch.get(&url, MAX_ICON + 1).ok()?;
        if status != 200 || body.is_empty() || body.len() > MAX_ICON {
            return None;
        }
        let mime = picture_type(&ctype, &body)?;
        Some(format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&body)
        ))
    })
}

/// What kind of picture this is, from its first bytes (the server's word is only used for SVG).
fn picture_type(ctype: &str, body: &[u8]) -> Option<&'static str> {
    if body.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if body.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if body.starts_with(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else if body.starts_with(b"GIF8") {
        Some("image/gif")
    } else if body.len() > 12 && &body[0..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        Some("image/webp")
    } else if ctype.contains("svg")
        || String::from_utf8_lossy(&body[..body.len().min(512)]).contains("<svg")
    {
        // Shown only through <img>, where a picture's scripts never run.
        Some("image/svg+xml")
    } else {
        None
    }
}

/// Icon addresses from a page's `<link rel="…icon…" href="…">` tags, best first.
fn icon_links(html: &str, base: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(i64, String)> = vec![];
    let mut from = 0;
    while let Some(at) = lower[from..].find("<link") {
        let start = from + at;
        let end = lower[start..]
            .find('>')
            .map(|e| start + e)
            .unwrap_or(lower.len());
        let tag = &html[start..end];
        let tag_l = &lower[start..end];
        from = end;
        let rel = attr(tag, tag_l, "rel")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !rel
            .split_whitespace()
            .any(|r| r == "icon" || r == "apple-touch-icon" || r == "apple-touch-icon-precomposed")
        {
            continue;
        }
        let Some(href) = attr(tag, tag_l, "href") else {
            continue;
        };
        let size = attr(tag, tag_l, "sizes")
            .and_then(|s| {
                s.split(['x', 'X'])
                    .next()
                    .and_then(|n| n.trim().parse::<i64>().ok())
            })
            .unwrap_or(if rel.contains("apple") { 180 } else { 16 });
        // Prefer about 64-256 px: big enough to look sharp, small enough to keep.
        let score =
            if size > 512 { 100 } else { size } + if rel.contains("apple") { 50 } else { 0 };
        if let Some(url) = absolute(&href, base) {
            found.push((score, url));
        }
    }
    found.sort_by_key(|b| std::cmp::Reverse(b.0));
    found.into_iter().map(|(_, u)| u).collect()
}

fn attr(tag: &str, tag_l: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(at) = tag_l[from..].find(name) {
        let i = from + at;
        from = i + name.len();
        let before_ok = i == 0 || tag_l.as_bytes()[i - 1].is_ascii_whitespace();
        let t = tag[from..].trim_start();
        if !before_ok || !t.starts_with('=') {
            continue;
        }
        let v = t[1..].trim_start();
        return Some(match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next().unwrap_or("").to_string(),
            _ => v
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_string(),
        });
    }
    None
}

/// Only HTTPS addresses on the web are followed.
fn absolute(href: &str, base: &str) -> Option<String> {
    let href = href.trim().replace("&amp;", "&");
    let url = if href.starts_with("https://") {
        href
    } else if let Some(rest) = href.strip_prefix("//") {
        format!("https://{rest}")
    } else if href.starts_with('/') {
        format!("{}{}", base.trim_end_matches('/'), href)
    } else if href.contains(':') {
        return None;
    } else {
        format!("{base}{href}")
    };
    url.starts_with("https://").then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_icon_links_best_first() {
        let html = r#"<html><head>
            <link rel="icon" href="/favicon-16.png" sizes="16x16">
            <LINK REL="apple-touch-icon" HREF="https://cdn.bank.com/touch.png">
            <link rel="stylesheet" href="/x.css">
            <link rel="shortcut icon" href='//static.bank.com/f.ico'>
            <link rel="icon" href="data:image/png;base64,AAAA">
            <link rel="icon" href="javascript:alert(1)">
        </head></html>"#;
        let links = icon_links(html, "https://bank.com/");
        assert_eq!(links[0], "https://cdn.bank.com/touch.png");
        assert!(links.contains(&"https://bank.com/favicon-16.png".to_string()));
        assert!(links.contains(&"https://static.bank.com/f.ico".to_string()));
        assert_eq!(links.len(), 3);
    }

    #[test]
    fn tells_pictures_from_pages() {
        assert_eq!(picture_type("", b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(
            picture_type("image/svg+xml", b"<?xml?><svg/>"),
            Some("image/svg+xml")
        );
        assert_eq!(
            picture_type("text/html", b"<!doctype html><title>404</title>"),
            None
        );
        assert_eq!(picture_type("image/png", b""), None);
    }

    #[test]
    fn every_brand_has_a_domain() {
        assert_eq!(domain_for("chase").as_deref(), Some("chase.com"));
        assert_eq!(domain_for("netflix").as_deref(), Some("netflix.com"));
        assert_eq!(domain_for("nope"), None);
    }
}
