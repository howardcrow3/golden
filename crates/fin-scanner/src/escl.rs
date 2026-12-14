//! AirScan / eSCL: the HTTP scanning protocol nearly every network scanner speaks.
//!
//! A scan is: ask what the scanner can do (`ScannerCapabilities`), post the settings to
//! `ScanJobs` (the answer's `Location` is the job), then fetch `NextDocument` from the job
//! until it says there are no more pages. With the feeder that drains the whole stack; on the
//! glass it is one page.
use std::time::{Duration, Instant};

use crate::{ScanError, ScanOptions, Scanned, Scanner, MAX_PAGES};

/// Letter, in the 300ths of an inch eSCL measures in.
const LETTER: (u32, u32) = (2550, 3300);
/// How long to wait for one page to come out of the scanner.
const PAGE_WAIT: Duration = Duration::from_secs(120);
/// How long a busy scanner gets to become free, and to have the next page ready.
const RETRY_FOR: Duration = Duration::from_secs(30);

fn client(timeout: Duration) -> Result<reqwest::blocking::Client, ScanError> {
    let builder = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(5))
        .no_proxy();
    // Scanners on the home network serve HTTPS with their own made-up certificate.
    #[cfg(feature = "tls")]
    let builder = builder.danger_accept_invalid_certs(true);
    builder.build().map_err(|e| ScanError::Other(e.to_string()))
}

/// The text of every element named `name` (any namespace prefix), in order.
pub fn values<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let mut out = vec![];
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[..gt];
        let after = &rest[gt + 1..];
        if tag.starts_with('/')
            || tag.starts_with('?')
            || tag.starts_with('!')
            || tag.ends_with('/')
        {
            rest = after;
            continue;
        }
        let tag_name = tag.split_whitespace().next().unwrap_or("");
        let local = tag_name.rsplit(':').next().unwrap_or(tag_name);
        if local == name {
            if let Some(end) = after.find('<') {
                let text = after[..end].trim();
                if !text.is_empty() {
                    out.push(text);
                }
            }
        }
        rest = after;
    }
    out
}

/// The first value of `name`.
pub fn value<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    values(xml, name).into_iter().next()
}

/// Whether an element named `name` is there at all.
pub fn has(xml: &str, name: &str) -> bool {
    [":", "<"].iter().any(|before| {
        [">", " ", "/"]
            .iter()
            .any(|after| xml.contains(&format!("{before}{name}{after}")))
    })
}

/// What a scanner can do, read from its `ScannerCapabilities`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub make_and_model: Option<String>,
    pub glass: bool,
    pub feeder: bool,
    pub duplex: bool,
    pub jpeg: bool,
    pub pdf: bool,
    /// Largest width and height, in 300ths of an inch.
    pub max: Option<(u32, u32)>,
    pub resolutions: Vec<u32>,
}

pub fn parse_capabilities(xml: &str) -> Capabilities {
    let formats: Vec<&str> = values(xml, "DocumentFormat")
        .into_iter()
        .chain(values(xml, "DocumentFormatExt"))
        .collect();
    let num = |n: &str| {
        values(xml, n)
            .into_iter()
            .filter_map(|v| v.parse::<u32>().ok())
            .max()
    };
    let mut resolutions: Vec<u32> = values(xml, "XResolution")
        .into_iter()
        .filter_map(|v| v.parse().ok())
        .collect();
    resolutions.sort_unstable();
    resolutions.dedup();
    Capabilities {
        make_and_model: value(xml, "MakeAndModel").map(unescape),
        glass: has(xml, "Platen"),
        feeder: has(xml, "Adf"),
        duplex: has(xml, "AdfDuplexInputCaps") || values(xml, "AdfOption").contains(&"Duplex"),
        jpeg: formats.contains(&"image/jpeg"),
        pdf: formats.contains(&"application/pdf"),
        max: num("MaxWidth").zip(num("MaxHeight")),
        resolutions,
    }
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// The closest resolution the scanner offers to the one asked for (not below it if it can).
pub fn pick_resolution(offered: &[u32], want: u32) -> u32 {
    if offered.is_empty() {
        return want;
    }
    offered
        .iter()
        .copied()
        .filter(|r| *r >= want)
        .min()
        .unwrap_or_else(|| *offered.iter().max().unwrap())
}

/// The `ScanSettings` document to post.
pub fn scan_settings(
    caps: &Capabilities,
    feeder: bool,
    duplex: bool,
    color: bool,
    dpi: u32,
) -> String {
    let (w, h) = match caps.max {
        Some((mw, mh)) => (LETTER.0.min(mw), LETTER.1.min(mh)),
        None => LETTER,
    };
    let format = if caps.jpeg || !caps.pdf {
        "image/jpeg"
    } else {
        "application/pdf"
    };
    let source = if feeder { "Feeder" } else { "Platen" };
    let duplex = if feeder && duplex && caps.duplex {
        "\n  <scan:Duplex>true</scan:Duplex>"
    } else {
        ""
    };
    let mode = if color { "RGB24" } else { "Grayscale8" };
    let dpi = pick_resolution(&caps.resolutions, dpi);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scan:ScanSettings xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm">
  <pwg:Version>2.63</pwg:Version>
  <pwg:ScanRegions>
    <pwg:ScanRegion>
      <pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits>
      <pwg:XOffset>0</pwg:XOffset>
      <pwg:YOffset>0</pwg:YOffset>
      <pwg:Width>{w}</pwg:Width>
      <pwg:Height>{h}</pwg:Height>
    </pwg:ScanRegion>
  </pwg:ScanRegions>
  <pwg:InputSource>{source}</pwg:InputSource>{duplex}
  <scan:ColorMode>{mode}</scan:ColorMode>
  <scan:XResolution>{dpi}</scan:XResolution>
  <scan:YResolution>{dpi}</scan:YResolution>
  <pwg:DocumentFormat>{format}</pwg:DocumentFormat>
  <scan:DocumentFormatExt>{format}</scan:DocumentFormatExt>
</scan:ScanSettings>"#
    )
}

/// Read the scanner's state, for a clearer error than "it said no".
fn status_error(http: &reqwest::blocking::Client, base: &str) -> Option<ScanError> {
    let xml = http
        .get(format!("{base}/ScannerStatus"))
        .send()
        .ok()?
        .text()
        .ok()?;
    let adf = value(&xml, "AdfState").unwrap_or("");
    if adf.contains("Empty") || adf.contains("NoMedia") {
        Some(ScanError::NoPaper)
    } else if adf.contains("Jam") {
        Some(ScanError::Jammed)
    } else if adf.contains("Open") {
        Some(ScanError::CoverOpen)
    } else if value(&xml, "State") == Some("Processing") {
        Some(ScanError::Busy)
    } else {
        None
    }
}

fn get_capabilities(
    http: &reqwest::blocking::Client,
    base: &str,
) -> Result<Capabilities, ScanError> {
    let resp = http
        .get(format!("{base}/ScannerCapabilities"))
        .send()
        .map_err(|_| ScanError::Unreachable)?;
    if !resp.status().is_success() {
        return Err(ScanError::Unreachable);
    }
    Ok(parse_capabilities(
        &resp.text().map_err(|_| ScanError::Unreachable)?,
    ))
}

/// The scanner at `base` (such as `http://192.168.1.20/eSCL`), described by itself.
pub fn describe(base: &str) -> Result<Scanner, ScanError> {
    let base = base.trim_end_matches('/');
    let caps = get_capabilities(&client(Duration::from_secs(8))?, base)?;
    Ok(scanner_for(
        base,
        caps.make_and_model
            .clone()
            .unwrap_or_else(|| "Network scanner".into()),
        &caps,
    ))
}

pub(crate) fn scanner_for(base: &str, name: String, caps: &Capabilities) -> Scanner {
    Scanner {
        id: format!("escl:{base}"),
        name,
        connection: "Network".into(),
        feeder: caps.feeder,
        duplex: caps.duplex,
        glass: caps.glass || !caps.feeder,
    }
}

/// Where the job lives: the `Location` header, made absolute.
fn job_url(base: &str, location: &str) -> String {
    let location = location.trim_end_matches('/');
    if location.starts_with("http://") || location.starts_with("https://") {
        return location.to_string();
    }
    // Relative: keep the scheme, host and port of base.
    let scheme_end = base.find("://").map(|i| i + 3).unwrap_or(0);
    let host_end = base[scheme_end..]
        .find('/')
        .map(|i| scheme_end + i)
        .unwrap_or(base.len());
    if location.starts_with('/') {
        format!("{}{location}", &base[..host_end])
    } else {
        format!("{base}/{location}")
    }
}

/// Scan from the scanner at `base`: JPEG pages (or PDF documents, from a scanner that only
/// makes PDFs) in feed order.
pub fn scan(base: &str, scanner: &Scanner, opts: &ScanOptions) -> Result<Scanned, ScanError> {
    let base = base.trim_end_matches('/');
    let http = client(PAGE_WAIT)?;
    let caps = get_capabilities(&http, base)?;
    let feeder = opts.use_feeder(scanner) && caps.feeder;
    let settings = scan_settings(&caps, feeder, opts.duplex, opts.color, opts.clamped_dpi());

    // Post the job; a busy scanner gets a little while to free up.
    let started = Instant::now();
    let job = loop {
        let resp = http
            .post(format!("{base}/ScanJobs"))
            .header("Content-Type", "text/xml")
            .body(settings.clone())
            .send()
            .map_err(|_| ScanError::Unreachable)?;
        let status = resp.status().as_u16();
        if status == 201 || status == 200 {
            let location = resp
                .headers()
                .get("Location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| ScanError::Other("the scanner didn't start a job".into()))?;
            break job_url(base, location);
        }
        if status == 503 && started.elapsed() < RETRY_FOR {
            std::thread::sleep(Duration::from_millis(1000));
            continue;
        }
        return Err(status_error(&http, base).unwrap_or(match status {
            503 => ScanError::Busy,
            409 if feeder => ScanError::NoPaper,
            _ => ScanError::Other(format!("the scanner refused the job ({status})")),
        }));
    };

    let mut pages = vec![];
    let mut waited = Instant::now();
    loop {
        let resp = match http.get(format!("{job}/NextDocument")).send() {
            Ok(r) => r,
            Err(_) if !pages.is_empty() => break,
            Err(_) => return Err(ScanError::Unreachable),
        };
        let status = resp.status().as_u16();
        match status {
            200 => {
                let bytes = resp
                    .bytes()
                    .map_err(|e| ScanError::Other(e.to_string()))?
                    .to_vec();
                if !bytes.is_empty() {
                    pages.push(bytes);
                }
                waited = Instant::now();
                if !feeder || pages.len() >= MAX_PAGES {
                    // The glass holds one page. Tidy the job up; some scanners want that.
                    let _ = http.delete(&job).send();
                    break;
                }
            }
            // Not ready yet (the page is still going through).
            503 if waited.elapsed() < RETRY_FOR => std::thread::sleep(Duration::from_millis(500)),
            // No more pages.
            404 | 410 => break,
            _ => {
                let _ = http.delete(&job).send();
                if pages.is_empty() {
                    return Err(status_error(&http, base)
                        .unwrap_or(ScanError::Other(format!("the scanner stopped ({status})"))));
                }
                // A jam part way: keep what came through, and say what happened.
                let why = status_error(&http, base).unwrap_or(ScanError::Jammed);
                return Ok(Scanned {
                    pages,
                    stopped: Some(why.to_string()),
                });
            }
        }
    }
    if pages.is_empty() {
        return Err(status_error(&http, base).unwrap_or(if feeder {
            ScanError::NoPaper
        } else {
            ScanError::Other("no pages came back".into())
        }));
    }
    Ok(Scanned {
        pages,
        stopped: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scan:ScannerCapabilities xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm">
<pwg:Version>2.63</pwg:Version>
<pwg:MakeAndModel>Brother MFC-L2750DW &amp; Co</pwg:MakeAndModel>
<scan:Platen><scan:PlatenInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3507</scan:MaxHeight>
<scan:SettingProfiles><scan:SettingProfile><scan:ColorModes><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes>
<scan:DocumentFormats><pwg:DocumentFormat>application/pdf</pwg:DocumentFormat><pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat></scan:DocumentFormats>
<scan:SupportedResolutions><scan:DiscreteResolutions>
<scan:DiscreteResolution><scan:XResolution>100</scan:XResolution><scan:YResolution>100</scan:YResolution></scan:DiscreteResolution>
<scan:DiscreteResolution><scan:XResolution>200</scan:XResolution><scan:YResolution>200</scan:YResolution></scan:DiscreteResolution>
<scan:DiscreteResolution><scan:XResolution>600</scan:XResolution><scan:YResolution>600</scan:YResolution></scan:DiscreteResolution>
</scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles></scan:PlatenInputCaps></scan:Platen>
<scan:Adf><scan:AdfSimplexInputCaps><scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>4200</scan:MaxHeight></scan:AdfSimplexInputCaps>
<scan:AdfDuplexInputCaps><scan:MaxWidth>2550</scan:MaxWidth></scan:AdfDuplexInputCaps></scan:Adf>
</scan:ScannerCapabilities>"#;

    #[test]
    fn reads_capabilities() {
        let c = parse_capabilities(CAPS);
        assert_eq!(
            c.make_and_model.as_deref(),
            Some("Brother MFC-L2750DW & Co")
        );
        assert!(c.glass && c.feeder && c.duplex && c.jpeg && c.pdf);
        assert_eq!(c.max, Some((2550, 4200)));
        assert_eq!(c.resolutions, vec![100, 200, 600]);
    }

    #[test]
    fn glass_only_scanner() {
        let xml = "<scan:ScannerCapabilities><scan:Platen><scan:PlatenInputCaps>\
            <pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat></scan:PlatenInputCaps></scan:Platen></scan:ScannerCapabilities>";
        let c = parse_capabilities(xml);
        assert!(c.glass && !c.feeder && !c.duplex && c.jpeg);
        assert_eq!(c.make_and_model, None);
    }

    #[test]
    fn element_values_ignore_prefixes_and_attributes() {
        let xml = r#"<a:X q="1">one</a:X><X>two</X><b:XY>no</b:XY><X/><a:X> </a:X><c:Z/>"#;
        assert_eq!(values(xml, "X"), vec!["one", "two"]);
        assert!(has(xml, "XY"));
        assert!(!has(xml, "Y"));
        assert!(has(xml, "Z"));
    }

    #[test]
    fn picks_the_nearest_resolution_at_or_above() {
        assert_eq!(pick_resolution(&[100, 200, 600], 300), 600);
        assert_eq!(pick_resolution(&[100, 200, 300, 600], 300), 300);
        assert_eq!(pick_resolution(&[75, 150], 300), 150);
        assert_eq!(pick_resolution(&[], 300), 300);
    }

    #[test]
    fn settings_ask_for_the_feeder_both_sides_in_jpeg() {
        let c = parse_capabilities(CAPS);
        let s = scan_settings(&c, true, true, false, 300);
        assert!(s.contains("<pwg:InputSource>Feeder</pwg:InputSource>"));
        assert!(s.contains("<scan:Duplex>true</scan:Duplex>"));
        assert!(s.contains("Grayscale8"));
        assert!(s.contains("<scan:XResolution>600</scan:XResolution>"));
        assert!(s.contains("<pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>"));
        assert!(s.contains("<pwg:Height>3300</pwg:Height>"));
        let glass = scan_settings(&c, false, true, true, 200);
        assert!(glass.contains("Platen") && !glass.contains("Duplex") && glass.contains("RGB24"));
    }

    #[test]
    fn pdf_only_scanners_get_asked_for_pdf() {
        let c = Capabilities {
            jpeg: false,
            pdf: true,
            ..parse_capabilities(CAPS)
        };
        assert!(scan_settings(&c, true, false, true, 300).contains("application/pdf"));
    }

    #[test]
    fn job_locations_become_absolute() {
        let base = "http://10.0.0.5:8080/eSCL";
        assert_eq!(
            job_url(base, "http://10.0.0.5:8080/eSCL/ScanJobs/7/"),
            "http://10.0.0.5:8080/eSCL/ScanJobs/7"
        );
        assert_eq!(
            job_url(base, "/eSCL/ScanJobs/7"),
            "http://10.0.0.5:8080/eSCL/ScanJobs/7"
        );
        assert_eq!(
            job_url(base, "ScanJobs/7"),
            "http://10.0.0.5:8080/eSCL/ScanJobs/7"
        );
    }
}
