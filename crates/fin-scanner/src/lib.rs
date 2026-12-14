//! Scanners on this computer or its network, and scanning pages from them.
//!
//! Two ways to reach a scanner:
//! - **Network scanners** (AirScan / eSCL, which nearly every scanner and all-in-one printer
//!   sold since about 2015 speaks): found on the local network, scanned over HTTP. Works the
//!   same on macOS and Windows. See [`escl`] and [`discover`].
//! - **Scanners plugged into a Windows PC** (WIA, Windows' own scanner layer). See [`wia`].
//! - **Scanners plugged into a Mac** (Image Capture). See [`icc`].
//!
//! Every scan comes back as JPEG pages, one per side of paper, in feed order. Nothing leaves
//! the local network.
use serde::{Deserialize, Serialize};

pub mod discover;
pub mod escl;
pub mod icc;
pub mod wia;

/// A scanner Golden can scan from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scanner {
    /// How to reach it: `escl:<base url>` or `wia:<device id>`. Stable between runs, so it can
    /// be remembered as the user's choice.
    pub id: String,
    /// The name to show, such as "Brother MFC-L2750DW".
    pub name: String,
    /// "Network" or "This computer".
    pub connection: String,
    /// It has a document feeder, so a stack of paper scans in one go.
    pub feeder: bool,
    /// The feeder scans both sides.
    pub duplex: bool,
    /// It has a glass to lay a page on.
    pub glass: bool,
}

/// Where the paper is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The document feeder if it has one, else the glass.
    #[default]
    Auto,
    Feeder,
    Glass,
}

/// How to scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOptions {
    pub source: Source,
    /// Scan both sides of each sheet (feeder only).
    pub duplex: bool,
    /// Colour, or else greyscale. Greyscale files are smaller; colour keeps logos.
    pub color: bool,
    /// Dots per inch. 300 reads well; more only makes bigger files.
    pub dpi: u32,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            source: Source::Auto,
            duplex: false,
            color: true,
            dpi: 300,
        }
    }
}

impl ScanOptions {
    /// Use the feeder? `Auto` picks it when there is one.
    pub fn use_feeder(&self, scanner: &Scanner) -> bool {
        match self.source {
            Source::Feeder => true,
            Source::Glass => false,
            Source::Auto => scanner.feeder || !scanner.glass,
        }
    }

    /// The dpi, kept to what scanners offer and text recognition needs.
    pub fn clamped_dpi(&self) -> u32 {
        self.dpi.clamp(150, 600)
    }
}

/// What came out of the scanner.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scanned {
    /// JPEG pages in feed order (or, from a scanner that only makes PDFs, PDF documents).
    pub pages: Vec<Vec<u8>>,
    /// Why the scan stopped early, when it did (a jam part way through the stack). The pages
    /// that came through are still here.
    pub stopped: Option<String>,
}

/// The most pages one scan takes, so a jammed feeder can't run forever.
pub const MAX_PAGES: usize = 200;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ScanError {
    #[error("The scanner didn't answer. Check it's on and on the same network, then try again.")]
    Unreachable,
    #[error("The scanner is busy. Wait for it to finish, then try again.")]
    Busy,
    #[error("There's no paper in the feeder.")]
    NoPaper,
    #[error("The feeder jammed. Clear it, then scan the rest.")]
    Jammed,
    #[error("The scanner's cover or feeder is open.")]
    CoverOpen,
    #[error("That scanner isn't available any more. Pick it again from the list.")]
    UnknownScanner,
    #[error("Scanning failed: {0}")]
    Other(String),
}

/// Find the scanners on the network (and, on Windows, plugged into this PC). Takes about
/// `wait_ms` to listen for network scanners.
pub fn list_scanners(wait_ms: u64) -> Vec<Scanner> {
    icc::start();
    let mut found = wia::list().unwrap_or_default();
    let network = discover::network_scanners(wait_ms);
    found.extend(icc::found());
    for s in network {
        if !found.iter().any(|f| f.id == s.id) {
            found.push(s);
        }
    }
    found.sort_by_key(|s| s.name.to_lowercase());
    found
}

/// Scan from `scanner`: JPEG pages in feed order.
pub fn scan(scanner: &Scanner, opts: &ScanOptions) -> Result<Scanned, ScanError> {
    if let Some(url) = scanner.id.strip_prefix("escl:") {
        escl::scan(url, scanner, opts)
    } else if let Some(device) = scanner.id.strip_prefix("wia:") {
        wia::scan(device, scanner, opts)
    } else if let Some(device) = scanner.id.strip_prefix("icc:") {
        icc::scan(device, scanner, opts)
    } else {
        Err(ScanError::UnknownScanner)
    }
}

/// A scanner found earlier, rebuilt from its id when the list isn't at hand: for a network
/// scanner, asks it what it can do.
pub fn scanner_from_id(id: &str) -> Result<Scanner, ScanError> {
    if let Some(url) = id.strip_prefix("escl:") {
        escl::describe(url)
    } else if id.starts_with("wia:") {
        wia::list()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(ScanError::UnknownScanner)
    } else {
        Err(ScanError::UnknownScanner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanner(feeder: bool, glass: bool) -> Scanner {
        Scanner {
            id: "escl:http://x/eSCL".into(),
            name: "X".into(),
            connection: "Network".into(),
            feeder,
            duplex: false,
            glass,
        }
    }

    #[test]
    fn auto_prefers_the_feeder() {
        let o = ScanOptions::default();
        assert!(o.use_feeder(&scanner(true, true)));
        assert!(!o.use_feeder(&scanner(false, true)));
        assert!(o.use_feeder(&scanner(true, false)));
        let glass = ScanOptions {
            source: Source::Glass,
            ..o
        };
        assert!(!glass.use_feeder(&scanner(true, true)));
    }

    #[test]
    fn dpi_is_kept_sensible() {
        let o = |dpi| ScanOptions {
            dpi,
            ..ScanOptions::default()
        };
        assert_eq!(o(72).clamped_dpi(), 150);
        assert_eq!(o(300).clamped_dpi(), 300);
        assert_eq!(o(1200).clamped_dpi(), 600);
    }

    #[test]
    fn unknown_ids_are_refused() {
        assert_eq!(
            scan(
                &Scanner {
                    id: "twain:1".into(),
                    ..scanner(true, true)
                },
                &ScanOptions::default()
            ),
            Err(ScanError::UnknownScanner)
        );
        assert_eq!(scanner_from_id("nope"), Err(ScanError::UnknownScanner));
    }
}
