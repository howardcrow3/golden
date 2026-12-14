//! Scanners plugged into (or installed on) a Windows PC, through WIA, Windows' own scanner
//! layer. Golden drives WIA's scripting interface from a short PowerShell script, so there is
//! no driver code to ship: whatever scanner Windows can use, Golden can use.
//!
//! On other systems there are no WIA scanners.
use crate::{ScanError, ScanOptions, Scanned, Scanner};

/// Lists scanners as `id<TAB>name<TAB>capabilities` lines. Capabilities are WIA's document
/// handling bits: 1 feeder, 2 glass, 4 both sides.
pub const LIST_SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
$dm = New-Object -ComObject WIA.DeviceManager
foreach ($d in $dm.DeviceInfos) {
  if ($d.Type -ne 1) { continue }
  $name = ''
  try { $name = $d.Properties.Item('Name').Value } catch {}
  $caps = 2
  try {
    $dev = $d.Connect()
    foreach ($p in $dev.Properties) { if ($p.PropertyID -eq 3086) { $caps = [int]$p.Value } }
  } catch {}
  Write-Output ("{0}`t{1}`t{2}" -f $d.DeviceID, $name, $caps)
}
"#;

/// Scans with the settings in `GOLDEN_WIA_*` environment variables, saving pages as
/// `page0001.jpg`, ... in `GOLDEN_WIA_OUT`. The last line says how it went: `OK <pages>`,
/// `STOP <hresult>` (stopped part way, pages kept) or `ERR <hresult>`.
pub const SCAN_SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
function Code($err) { $e = $err.Exception; while ($e.InnerException) { $e = $e.InnerException }; '{0:X8}' -f $e.HResult }
function SetProp($props, $id, $val) { foreach ($p in $props) { if ($p.PropertyID -eq $id) { try { $p.Value = $val } catch {} } } }
$dm = New-Object -ComObject WIA.DeviceManager
$info = $null
foreach ($d in $dm.DeviceInfos) { if ($d.DeviceID -eq $env:GOLDEN_WIA_DEVICE) { $info = $d } }
if (-not $info) { Write-Output 'ERR UNKNOWN'; exit 0 }
try { $dev = $info.Connect() } catch { Write-Output ('ERR ' + (Code $_)); exit 0 }
$feeder = $env:GOLDEN_WIA_FEEDER -eq '1'
if ($feeder) { if ($env:GOLDEN_WIA_DUPLEX -eq '1') { $h = 5 } else { $h = 1 } } else { $h = 2 }
SetProp $dev.Properties 3088 $h
SetProp $dev.Properties 3096 1
$item = $dev.Items.Item(1)
if ($env:GOLDEN_WIA_COLOR -eq '1') { $intent = 1 } else { $intent = 2 }
SetProp $item.Properties 6146 $intent
SetProp $item.Properties 6147 ([int]$env:GOLDEN_WIA_DPI)
SetProp $item.Properties 6148 ([int]$env:GOLDEN_WIA_DPI)
$jpeg = '{B96B3CAE-0728-11D3-9D7B-0000F81EF32E}'
$n = 0
while ($true) {
  try { $img = $item.Transfer($jpeg) } catch {
    $c = Code $_
    if ($n -gt 0 -and $c -eq '80210003') { break }
    if ($n -gt 0) { Write-Output ('STOP ' + $c); exit 0 }
    Write-Output ('ERR ' + $c); exit 0
  }
  if ($img.FormatID -ne $jpeg) {
    $ip = New-Object -ComObject WIA.ImageProcess
    $ip.Filters.Add($ip.FilterInfos.Item('Convert').FilterID)
    $ip.Filters.Item(1).Properties.Item('FormatID').Value = $jpeg
    $ip.Filters.Item(1).Properties.Item('Quality').Value = 85
    $img = $ip.Apply($img)
  }
  $n++
  $img.SaveFile((Join-Path $env:GOLDEN_WIA_OUT ('page{0:D4}.jpg' -f $n)))
  if (-not $feeder -or $n -ge [int]$env:GOLDEN_WIA_MAX) { break }
}
Write-Output ('OK ' + $n)
"#;

/// Read the list script's output.
pub fn parse_list(out: &str) -> Vec<Scanner> {
    out.lines()
        .filter_map(|line| {
            let mut parts = line.trim_end_matches('\r').split('\t');
            let id = parts.next()?.trim();
            let name = parts.next().unwrap_or("").trim();
            let caps: u32 = parts
                .next()
                .and_then(|c| c.trim().parse().ok())
                .unwrap_or(2);
            if id.is_empty() {
                return None;
            }
            let feeder = caps & 1 != 0;
            Some(Scanner {
                id: format!("wia:{id}"),
                name: if name.is_empty() {
                    "Scanner".into()
                } else {
                    name.into()
                },
                connection: "This computer".into(),
                feeder,
                duplex: feeder && caps & 4 != 0,
                glass: caps & 2 != 0 || !feeder,
            })
        })
        .collect()
}

/// What a WIA error code means for the person scanning.
pub fn error_for(code: &str) -> ScanError {
    match code.trim().to_uppercase().as_str() {
        "UNKNOWN" => ScanError::UnknownScanner,
        "80210003" => ScanError::NoPaper,
        "80210002" => ScanError::Jammed,
        "80210006" => ScanError::Busy,
        "80210016" => ScanError::CoverOpen,
        "80210005" | "80210015" => ScanError::Unreachable,
        "80210064" => ScanError::Other("the scan was cancelled".into()),
        other => ScanError::Other(format!("Windows reported {other}")),
    }
}

/// The result line of the scan script.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Done(usize),
    Stopped(String),
    Failed(String),
}

pub fn parse_outcome(out: &str) -> Outcome {
    let last = out
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("");
    if let Some(n) = last.strip_prefix("OK ") {
        Outcome::Done(n.trim().parse().unwrap_or(0))
    } else if let Some(c) = last.strip_prefix("STOP ") {
        Outcome::Stopped(c.trim().to_string())
    } else if let Some(c) = last.strip_prefix("ERR ") {
        Outcome::Failed(c.trim().to_string())
    } else {
        Outcome::Failed(if last.is_empty() {
            "no answer".into()
        } else {
            last.to_string()
        })
    }
}

/// Read back the pages the scan script saved, in order.
pub fn read_pages(dir: &std::path::Path) -> Vec<Vec<u8>> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "jpg"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .filter_map(|p| std::fs::read(p).ok())
        .collect()
}

#[cfg(windows)]
fn powershell(script: &str, env: &[(&str, String)]) -> Result<String, ScanError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let dir = std::env::temp_dir().join(format!("golden-wia-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| ScanError::Other(e.to_string()))?;
    let file = dir.join("wia.ps1");
    std::fs::write(&file, script).map_err(|e| ScanError::Other(e.to_string()))?;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(&file);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| ScanError::Other(e.to_string()));
    let _ = std::fs::remove_file(&file);
    let out = out?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The WIA scanners on this PC (none, off Windows).
pub fn list() -> Result<Vec<Scanner>, ScanError> {
    #[cfg(windows)]
    {
        Ok(parse_list(&powershell(LIST_SCRIPT, &[])?))
    }
    #[cfg(not(windows))]
    {
        Ok(vec![])
    }
}

/// Scan from the WIA scanner `device`.
pub fn scan(device: &str, scanner: &Scanner, opts: &ScanOptions) -> Result<Scanned, ScanError> {
    #[cfg(windows)]
    {
        let out_dir = std::env::temp_dir().join(format!(
            "golden-scan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&out_dir).map_err(|e| ScanError::Other(e.to_string()))?;
        let flag = |b: bool| if b { "1".to_string() } else { "0".to_string() };
        let result = powershell(
            SCAN_SCRIPT,
            &[
                ("GOLDEN_WIA_DEVICE", device.to_string()),
                ("GOLDEN_WIA_OUT", out_dir.to_string_lossy().into_owned()),
                ("GOLDEN_WIA_FEEDER", flag(opts.use_feeder(scanner))),
                ("GOLDEN_WIA_DUPLEX", flag(opts.duplex && scanner.duplex)),
                ("GOLDEN_WIA_COLOR", flag(opts.color)),
                ("GOLDEN_WIA_DPI", opts.clamped_dpi().to_string()),
                ("GOLDEN_WIA_MAX", crate::MAX_PAGES.to_string()),
            ],
        );
        let pages = read_pages(&out_dir);
        let _ = std::fs::remove_dir_all(&out_dir);
        match parse_outcome(&result?) {
            Outcome::Done(_) if !pages.is_empty() => Ok(Scanned {
                pages,
                stopped: None,
            }),
            Outcome::Done(_) => Err(ScanError::Other("no pages came back".into())),
            Outcome::Stopped(code) => Ok(Scanned {
                pages,
                stopped: Some(error_for(&code).to_string()),
            }),
            Outcome::Failed(code) => Err(error_for(&code)),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (device, scanner, opts);
        Err(ScanError::UnknownScanner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scanner_list() {
        let out = "{6BDD1FC6-810F-11D0-BEC7-08002BE2092F}\\0000\tCanon DR-C225\t5\r\n\
                   {6BDD1FC6-810F-11D0-BEC7-08002BE2092F}\\0001\tEpson Perfection V39\t2\r\n\
                   \n";
        let list = parse_list(out);
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0].id,
            "wia:{6BDD1FC6-810F-11D0-BEC7-08002BE2092F}\\0000"
        );
        assert_eq!(list[0].name, "Canon DR-C225");
        assert!(list[0].feeder && list[0].duplex && !list[0].glass);
        assert!(!list[1].feeder && !list[1].duplex && list[1].glass);
        assert_eq!(list[1].connection, "This computer");
    }

    #[test]
    fn reads_how_a_scan_went() {
        assert_eq!(parse_outcome("warming up\nOK 12\n"), Outcome::Done(12));
        assert_eq!(
            parse_outcome("STOP 80210002"),
            Outcome::Stopped("80210002".into())
        );
        assert_eq!(
            parse_outcome("ERR 80210003\r\n"),
            Outcome::Failed("80210003".into())
        );
        assert_eq!(parse_outcome(""), Outcome::Failed("no answer".into()));
    }

    #[test]
    fn explains_wia_errors() {
        assert_eq!(error_for("80210003"), ScanError::NoPaper);
        assert_eq!(error_for("80210002"), ScanError::Jammed);
        assert_eq!(error_for("80210006"), ScanError::Busy);
        assert_eq!(error_for("80210016"), ScanError::CoverOpen);
        assert_eq!(error_for("UNKNOWN"), ScanError::UnknownScanner);
        assert!(matches!(error_for("8000FFFF"), ScanError::Other(_)));
    }

    #[test]
    fn scripts_take_settings_from_the_environment_only() {
        // Nothing the user typed is pasted into the script.
        assert!(SCAN_SCRIPT.contains("$env:GOLDEN_WIA_DEVICE"));
        assert!(!SCAN_SCRIPT.contains("{device}"));
        assert!(LIST_SCRIPT.contains("WIA.DeviceManager"));
    }

    #[test]
    fn reads_saved_pages_in_order() {
        let dir = std::env::temp_dir().join(format!("fin-scanner-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("page0002.jpg"), b"two").unwrap();
        std::fs::write(dir.join("page0001.jpg"), b"one").unwrap();
        std::fs::write(dir.join("wia.ps1"), b"x").unwrap();
        assert_eq!(read_pages(&dir), vec![b"one".to_vec(), b"two".to_vec()]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(not(windows))]
    #[test]
    fn no_wia_off_windows() {
        assert_eq!(list().unwrap(), vec![]);
    }
}
