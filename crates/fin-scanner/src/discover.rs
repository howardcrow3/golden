//! Finding network scanners: they announce themselves on the local network (Bonjour / mDNS)
//! as `_uscan._tcp` (HTTP) or `_uscans._tcp` (HTTPS).
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::Scanner;

const HTTP: &str = "_uscan._tcp.local.";
const HTTPS: &str = "_uscans._tcp.local.";

/// One announcement, boiled down to what matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    /// The instance name, such as "Brother MFC-L2750DW series".
    pub instance: String,
    pub https: bool,
    pub host: String,
    pub port: u16,
    /// TXT `rs`: where the eSCL resources live, usually "eSCL".
    pub resource: Option<String>,
    /// TXT `ty`: the model name.
    pub model: Option<String>,
    /// TXT `uuid`: the same scanner over HTTP and HTTPS shares it.
    pub uuid: Option<String>,
    /// TXT `is`: input sources, such as "platen,adf".
    pub sources: Option<String>,
    /// TXT `duplex`: "T" when the feeder scans both sides.
    pub duplex: Option<String>,
}

/// The base URL for eSCL requests.
pub fn base_url(a: &Announcement) -> String {
    let scheme = if a.https { "https" } else { "http" };
    let host = if a.host.contains(':') {
        format!("[{}]", a.host)
    } else {
        a.host.clone()
    };
    let rs = a.resource.as_deref().unwrap_or("eSCL").trim_matches('/');
    let default_port = if a.https { 443 } else { 80 };
    let port = if a.port == default_port {
        String::new()
    } else {
        format!(":{}", a.port)
    };
    if rs.is_empty() {
        format!("{scheme}://{host}{port}")
    } else {
        format!("{scheme}://{host}{port}/{rs}")
    }
}

/// Turn announcements into scanners: one per device (HTTP preferred over HTTPS when a scanner
/// offers both), named by its model.
pub fn scanners_from(announcements: &[Announcement]) -> Vec<Scanner> {
    let mut by_device: BTreeMap<String, &Announcement> = BTreeMap::new();
    for a in announcements {
        let key = a
            .uuid
            .clone()
            .map(|u| u.to_lowercase())
            .unwrap_or_else(|| format!("{}|{}", a.host, a.instance));
        match by_device.get(&key) {
            Some(existing) if !existing.https => {}
            _ => {
                by_device.insert(key, a);
            }
        }
    }
    by_device
        .values()
        .map(|a| {
            let sources = a.sources.as_deref().unwrap_or("").to_lowercase();
            let feeder = sources.contains("adf") || sources.contains("feeder");
            Scanner {
                id: format!("escl:{}", base_url(a)),
                name: a
                    .model
                    .clone()
                    .filter(|m| !m.trim().is_empty())
                    .unwrap_or_else(|| a.instance.clone()),
                connection: "Network".into(),
                feeder,
                duplex: feeder
                    && a.duplex
                        .as_deref()
                        .is_some_and(|d| d.eq_ignore_ascii_case("t")),
                glass: sources.is_empty() || sources.contains("platen"),
            }
        })
        .collect()
}

/// Listen for scanners on the network for about `wait_ms`.
pub fn network_scanners(wait_ms: u64) -> Vec<Scanner> {
    scanners_from(&listen(Duration::from_millis(wait_ms)))
}

fn listen(wait: Duration) -> Vec<Announcement> {
    let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
        return vec![];
    };
    let receivers: Vec<_> = [HTTP, HTTPS]
        .iter()
        .filter_map(|t| daemon.browse(t).ok().map(|r| (*t, r)))
        .collect();
    let mut found = vec![];
    let end = Instant::now() + wait;
    while Instant::now() < end {
        for (ty, rx) in &receivers {
            while let Ok(event) = rx.try_recv() {
                if let mdns_sd::ServiceEvent::ServiceResolved(info) = event {
                    let v4 = info.get_addresses_v4();
                    let host = match v4.iter().min() {
                        Some(ip) => ip.to_string(),
                        None => info.get_hostname().trim_end_matches('.').to_string(),
                    };
                    let txt = |k: &str| {
                        info.txt_properties
                            .get_property_val_str(k)
                            .map(str::to_string)
                    };
                    let instance = mdns_sd::instance_name_unescaped(info.get_fullname());
                    let instance = instance
                        .strip_suffix(&format!(".{ty}"))
                        .unwrap_or(&instance)
                        .to_string();
                    found.push(Announcement {
                        instance,
                        https: *ty == HTTPS,
                        host,
                        port: info.get_port(),
                        resource: txt("rs"),
                        model: txt("ty"),
                        uuid: txt("uuid").or_else(|| txt("UUID")),
                        sources: txt("is"),
                        duplex: txt("duplex"),
                    });
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    for (ty, _) in &receivers {
        let _ = daemon.stop_browse(ty);
    }
    let _ = daemon.shutdown();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ann(https: bool, port: u16) -> Announcement {
        Announcement {
            instance: "Brother MFC-L2750DW series".into(),
            https,
            host: "192.168.1.20".into(),
            port,
            resource: Some("eSCL".into()),
            model: Some("Brother MFC-L2750DW".into()),
            uuid: Some("E3248000-80CE-11DB-8000-30055C773BCF".into()),
            sources: Some("platen,adf".into()),
            duplex: Some("T".into()),
        }
    }

    #[test]
    fn base_urls() {
        assert_eq!(base_url(&ann(false, 80)), "http://192.168.1.20/eSCL");
        assert_eq!(base_url(&ann(true, 443)), "https://192.168.1.20/eSCL");
        assert_eq!(base_url(&ann(false, 8080)), "http://192.168.1.20:8080/eSCL");
        let mut a = ann(false, 80);
        a.resource = Some("/".into());
        a.host = "fe80::1".into();
        assert_eq!(base_url(&a), "http://[fe80::1]");
        a.resource = None;
        assert_eq!(base_url(&a), "http://[fe80::1]/eSCL");
    }

    #[test]
    fn one_scanner_per_device_preferring_http() {
        let mut other = ann(false, 80);
        other.uuid = Some("other".into());
        other.host = "192.168.1.30".into();
        other.model = None;
        other.instance = "HP OfficeJet".into();
        other.sources = Some("platen".into());
        other.duplex = None;
        let list = scanners_from(&[ann(true, 443), ann(false, 80), other]);
        assert_eq!(list.len(), 2);
        let brother = list
            .iter()
            .find(|s| s.name == "Brother MFC-L2750DW")
            .unwrap();
        assert_eq!(brother.id, "escl:http://192.168.1.20/eSCL");
        assert!(brother.feeder && brother.duplex && brother.glass);
        let hp = list.iter().find(|s| s.name == "HP OfficeJet").unwrap();
        assert!(!hp.feeder && !hp.duplex && hp.glass);
    }

    #[test]
    fn https_only_scanners_are_kept() {
        let list = scanners_from(&[ann(true, 443)]);
        assert_eq!(list[0].id, "escl:https://192.168.1.20/eSCL");
    }
}
