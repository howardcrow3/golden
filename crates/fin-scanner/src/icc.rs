//! Scanners plugged into a Mac by USB, through Image Capture (the ImageCaptureCore framework,
//! the same one the Image Capture app uses). Network scanners are left to [`crate::escl`], so
//! each scanner is listed once.
//!
//! Image Capture talks to its delegates on the main thread, which the desktop app's event
//! loop keeps running. Golden's side runs on a worker thread: it asks the main thread to do
//! each step and waits for the delegate's answer on a channel, with a time limit on every
//! wait so a scanner that goes quiet can't hang the app.

/// Letter, in inches.
pub const LETTER: (f64, f64) = (8.5, 11.0);

/// The scan area: Letter, kept inside what the scanner can reach.
pub fn scan_area(physical: (f64, f64)) -> (f64, f64) {
    let w = if physical.0 > 0.0 {
        LETTER.0.min(physical.0)
    } else {
        LETTER.0
    };
    let h = if physical.1 > 0.0 {
        LETTER.1.min(physical.1)
    } else {
        LETTER.1
    };
    (w, h)
}

/// Turn a scanner's name and Image Capture id into Golden's scanner.
pub fn scanner_for(uuid: &str, name: &str) -> crate::Scanner {
    crate::Scanner {
        id: format!("icc:{uuid}"),
        name: if name.trim().is_empty() {
            "USB scanner".into()
        } else {
            name.trim().into()
        },
        connection: "This computer".into(),
        // Not known until a session is open; the scan falls back to what the scanner has.
        feeder: true,
        duplex: true,
        glass: true,
    }
}

#[cfg(target_os = "macos")]
pub use mac::{found, scan, start};

#[cfg(not(target_os = "macos"))]
pub fn start() {}

#[cfg(not(target_os = "macos"))]
pub fn found() -> Vec<crate::Scanner> {
    vec![]
}

#[cfg(not(target_os = "macos"))]
pub fn scan(
    _id: &str,
    _scanner: &crate::Scanner,
    _opts: &crate::ScanOptions,
) -> Result<crate::Scanned, crate::ScanError> {
    Err(crate::ScanError::UnknownScanner)
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass, Message};
    use objc2_foundation::{NSError, NSPoint, NSRect, NSSize, NSString, NSURL};
    use objc2_image_capture_core::{
        ICDevice, ICDeviceBrowser, ICDeviceBrowserDelegate, ICDeviceDelegate, ICDeviceTypeMask,
        ICScannerBitDepth, ICScannerDevice, ICScannerDeviceDelegate, ICScannerDocumentType,
        ICScannerFunctionalUnit, ICScannerFunctionalUnitDocumentFeeder,
        ICScannerFunctionalUnitFlatbed, ICScannerFunctionalUnitType, ICScannerMeasurementUnit,
        ICScannerPixelDataType, ICScannerTransferMode,
    };

    use crate::{ScanError, ScanOptions, Scanned, Scanner, MAX_PAGES};

    /// Scanners the browser has seen, readable from any thread.
    static FOUND: Mutex<Vec<Scanner>> = Mutex::new(vec![]);

    /// Objects that live on the main thread.
    #[derive(Default)]
    struct Main {
        browser: Option<Retained<ICDeviceBrowser>>,
        browser_delegate: Option<Retained<BrowserDelegate>>,
        devices: Vec<Retained<ICScannerDevice>>,
        scan_delegate: Option<Retained<ScanDelegate>>,
    }

    thread_local! {
        static MAIN: RefCell<Main> = RefCell::new(Main::default());
    }

    fn on_main(work: impl FnOnce() + Send + 'static) {
        dispatch2::DispatchQueue::main().exec_async(work);
    }

    fn device_id(device: &ICDevice) -> String {
        // SAFETY: plain property reads on a live device.
        unsafe {
            device
                .UUIDString()
                .or_else(|| device.persistentIDString())
                .or_else(|| device.name())
                .map(|s| s.to_string())
                .unwrap_or_default()
        }
    }

    fn message(error: Option<&NSError>) -> Option<String> {
        error.map(|e| e.localizedDescription().to_string())
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements and BrowserDelegate has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "GoldenScannerBrowserDelegate"]
        struct BrowserDelegate;

        unsafe impl NSObjectProtocol for BrowserDelegate {}

        unsafe impl ICDeviceBrowserDelegate for BrowserDelegate {
            #[unsafe(method(deviceBrowser:didAddDevice:moreComing:))]
            fn did_add(&self, _browser: &ICDeviceBrowser, device: &ICDevice, _more: bool) {
                let Some(scanner) = device.downcast_ref::<ICScannerDevice>() else {
                    return;
                };
                let id = device_id(device);
                // SAFETY: property read on a live device.
                let name = unsafe { device.name() }
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let retained: Retained<ICScannerDevice> = scanner.retain();
                MAIN.with(|m| m.borrow_mut().devices.push(retained));
                let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
                let s = super::scanner_for(&id, &name);
                if !found.iter().any(|f| f.id == s.id) {
                    found.push(s);
                }
            }

            #[unsafe(method(deviceBrowser:didRemoveDevice:moreGoing:))]
            fn did_remove(&self, _browser: &ICDeviceBrowser, device: &ICDevice, _more: bool) {
                let id = format!("icc:{}", device_id(device));
                MAIN.with(|m| {
                    m.borrow_mut()
                        .devices
                        .retain(|d| format!("icc:{}", device_id(d)) != id)
                });
                FOUND
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|f| f.id != id);
            }
        }
    );

    /// What the scanner's delegate hears, passed to the waiting worker.
    #[derive(Debug)]
    enum Event {
        Missing,
        Opened(Option<String>),
        Selected(usize, Option<String>),
        Units {
            feeder: bool,
            glass: bool,
            selected: usize,
        },
        Started(Result<(), String>),
        Page(String),
        Done(Option<String>),
        Removed,
    }

    struct ScanIvars {
        tx: Mutex<Sender<Event>>,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements and ScanDelegate has no Drop.
        #[unsafe(super(NSObject))]
        #[name = "GoldenScannerDeviceDelegate"]
        #[ivars = ScanIvars]
        struct ScanDelegate;

        unsafe impl NSObjectProtocol for ScanDelegate {}

        unsafe impl ICDeviceDelegate for ScanDelegate {
            #[unsafe(method(device:didCloseSessionWithError:))]
            fn closed(&self, _device: &ICDevice, _error: Option<&NSError>) {}

            #[unsafe(method(didRemoveDevice:))]
            fn removed(&self, _device: &ICDevice) {
                self.send(Event::Removed);
            }

            #[unsafe(method(device:didOpenSessionWithError:))]
            fn opened(&self, _device: &ICDevice, error: Option<&NSError>) {
                self.send(Event::Opened(message(error)));
            }
        }

        unsafe impl ICScannerDeviceDelegate for ScanDelegate {
            #[unsafe(method(scannerDevice:didSelectFunctionalUnit:error:))]
            fn selected(
                &self,
                _scanner: &ICScannerDevice,
                unit: &ICScannerFunctionalUnit,
                error: Option<&NSError>,
            ) {
                // SAFETY: property read on a live unit.
                let kind = unsafe { unit.r#type() }.0;
                self.send(Event::Selected(kind, message(error)));
            }

            #[unsafe(method(scannerDevice:didScanToURL:))]
            fn page(&self, _scanner: &ICScannerDevice, url: &NSURL) {
                if let Some(path) = url.path() {
                    self.send(Event::Page(path.to_string()));
                }
            }

            #[unsafe(method(scannerDevice:didCompleteScanWithError:))]
            fn done(&self, _scanner: &ICScannerDevice, error: Option<&NSError>) {
                self.send(Event::Done(message(error)));
            }
        }
    );

    impl ScanDelegate {
        fn new(tx: Sender<Event>) -> Retained<Self> {
            let this = Self::alloc().set_ivars(ScanIvars { tx: Mutex::new(tx) });
            // SAFETY: NSObject's init.
            unsafe { msg_send![super(this), init] }
        }

        fn send(&self, event: Event) {
            let _ = self.ivars().tx.lock().map(|tx| tx.send(event));
        }
    }

    /// Start looking for USB scanners (once). Results build up in [`found`].
    pub fn start() {
        on_main(|| {
            MAIN.with(|m| {
                let mut m = m.borrow_mut();
                if m.browser.is_some() {
                    return;
                }
                let delegate: Retained<BrowserDelegate> = {
                    let this = BrowserDelegate::alloc().set_ivars(());
                    // SAFETY: NSObject's init.
                    unsafe { msg_send![super(this), init] }
                };
                // SAFETY: the browser and its delegate are kept alive in MAIN for the life of
                // the app, and only touched on the main thread.
                unsafe {
                    let browser = ICDeviceBrowser::new();
                    browser.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                    // Scanners on this Mac only: network scanners come through AirScan.
                    browser.setBrowsedDeviceTypeMask(ICDeviceTypeMask(0x0000_0002 | 0x0000_0100));
                    browser.start();
                    m.browser = Some(browser);
                }
                m.browser_delegate = Some(delegate);
            })
        });
    }

    /// The USB scanners found so far.
    pub fn found() -> Vec<Scanner> {
        FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Run `work` on the main thread with the device `id`; a missing device says so.
    fn with_device(
        id: String,
        tx: Sender<Event>,
        work: impl FnOnce(&ICScannerDevice, &Sender<Event>) + Send + 'static,
    ) {
        on_main(move || {
            let device = MAIN.with(|m| {
                m.borrow()
                    .devices
                    .iter()
                    .find(|d| device_id(d) == id)
                    .cloned()
            });
            match device {
                Some(d) => work(&d, &tx),
                None => {
                    let _ = tx.send(Event::Missing);
                }
            }
        });
    }

    fn wait(rx: &Receiver<Event>, limit: Duration) -> Result<Event, ScanError> {
        match rx.recv_timeout(limit) {
            Ok(Event::Missing) | Ok(Event::Removed) => Err(ScanError::UnknownScanner),
            Ok(e) => Ok(e),
            Err(RecvTimeoutError::Timeout) => Err(ScanError::Unreachable),
            Err(RecvTimeoutError::Disconnected) => {
                Err(ScanError::Other("the scanner went away".into()))
            }
        }
    }

    fn close(id: String, tx: Sender<Event>) {
        with_device(id, tx, |d, _| {
            // SAFETY: closing the session and dropping our delegate on the main thread.
            unsafe {
                d.requestCloseSession();
                d.setDelegate(None);
            }
            MAIN.with(|m| m.borrow_mut().scan_delegate = None);
        });
    }

    /// Scan from the USB scanner with Image Capture id `id`.
    pub fn scan(id: &str, _scanner: &Scanner, opts: &ScanOptions) -> Result<Scanned, ScanError> {
        let (tx, rx) = channel();
        let dir = std::env::temp_dir().join(format!(
            "golden-icc-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).map_err(|e| ScanError::Other(e.to_string()))?;

        // Open a session, with our delegate listening.
        with_device(id.to_string(), tx.clone(), |d, tx| {
            let delegate = ScanDelegate::new(tx.clone());
            // SAFETY: the delegate is kept alive in MAIN until the session is closed.
            unsafe {
                d.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                d.requestOpenSession();
            }
            MAIN.with(|m| m.borrow_mut().scan_delegate = Some(delegate));
        });
        let result = run(id, opts, &dir, &tx, &rx);
        close(id.to_string(), tx);
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn run(
        id: &str,
        opts: &ScanOptions,
        dir: &std::path::Path,
        tx: &Sender<Event>,
        rx: &Receiver<Event>,
    ) -> Result<Scanned, ScanError> {
        // Wait for the session (the scanner may also say which unit it picked by itself).
        let open_by = Instant::now() + Duration::from_secs(30);
        loop {
            match wait(rx, open_by.saturating_duration_since(Instant::now()))? {
                Event::Opened(None) => break,
                Event::Opened(Some(e)) => return Err(ScanError::Other(e)),
                _ => continue,
            }
        }
        // Give the scanner a moment to pick its default unit, then see what it has.
        std::thread::sleep(Duration::from_millis(500));
        while rx.try_recv().is_ok() {}
        with_device(id.to_string(), tx.clone(), |d, tx| {
            // SAFETY: property reads on the open device.
            let (types, selected) = unsafe {
                let types: Vec<usize> = d
                    .availableFunctionalUnitTypes()
                    .iter()
                    .map(|n| n.unsignedIntegerValue())
                    .collect();
                (types, d.selectedFunctionalUnit().r#type().0)
            };
            let _ = tx.send(Event::Units {
                feeder: types.contains(&ICScannerFunctionalUnitType::DocumentFeeder.0),
                glass: types.contains(&ICScannerFunctionalUnitType::Flatbed.0),
                selected,
            });
        });
        let (feeder_ok, glass_ok, selected) = loop {
            if let Event::Units {
                feeder,
                glass,
                selected,
            } = wait(rx, Duration::from_secs(15))?
            {
                break (feeder, glass, selected);
            }
        };
        let want_feeder = match opts.source {
            crate::Source::Glass => !glass_ok,
            _ => feeder_ok,
        };
        let want = if want_feeder {
            ICScannerFunctionalUnitType::DocumentFeeder.0
        } else {
            ICScannerFunctionalUnitType::Flatbed.0
        };
        if selected != want {
            with_device(id.to_string(), tx.clone(), move |d, _| {
                // SAFETY: selecting a unit on the open device.
                unsafe { d.requestSelectFunctionalUnit(ICScannerFunctionalUnitType(want)) }
            });
            let by = Instant::now() + Duration::from_secs(20);
            loop {
                match wait(rx, by.saturating_duration_since(Instant::now()))? {
                    Event::Selected(kind, None) if kind == want => break,
                    Event::Selected(kind, Some(e)) if kind == want => {
                        return Err(ScanError::Other(e))
                    }
                    _ => continue,
                }
            }
        }

        // Set it up and scan.
        let (dpi, color, duplex) = (opts.clamped_dpi() as usize, opts.color, opts.duplex);
        let folder = dir.to_string_lossy().into_owned();
        with_device(id.to_string(), tx.clone(), move |d, tx| {
            // SAFETY: configuring the selected unit and starting the scan on the main thread.
            let started = unsafe {
                d.setTransferMode(ICScannerTransferMode::FileBased);
                d.setDownloadsDirectory(&NSURL::fileURLWithPath(&NSString::from_str(&folder)));
                d.setDocumentName(&NSString::from_str("page"));
                d.setDocumentUTI(&NSString::from_str("public.jpeg"));
                let unit = d.selectedFunctionalUnit();
                unit.setMeasurementUnit(ICScannerMeasurementUnit::Inches);
                let res = unit.supportedResolutions();
                let r = if res.containsIndex(dpi) {
                    dpi
                } else {
                    let up = res.indexGreaterThanOrEqualToIndex(dpi);
                    if up == isize::MAX as usize {
                        res.lastIndex()
                    } else {
                        up
                    }
                };
                if r != isize::MAX as usize {
                    unit.setResolution(r);
                }
                unit.setPixelDataType(if color {
                    ICScannerPixelDataType::RGB
                } else {
                    ICScannerPixelDataType::Gray
                });
                unit.setBitDepth(ICScannerBitDepth::Depth8Bits);
                if let Some(f) = unit.downcast_ref::<ICScannerFunctionalUnitDocumentFeeder>() {
                    f.setDocumentType(ICScannerDocumentType::TypeUSLetter);
                    f.setDuplexScanningEnabled(duplex && f.supportsDuplexScanning());
                    let size = f.documentSize();
                    let (w, h) = super::scan_area((size.width, size.height));
                    unit.setScanArea(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h)));
                } else {
                    if let Some(f) = unit.downcast_ref::<ICScannerFunctionalUnitFlatbed>() {
                        f.setDocumentType(ICScannerDocumentType::TypeUSLetter);
                    }
                    let size = unit.physicalSize();
                    let (w, h) = super::scan_area((size.width, size.height));
                    unit.setScanArea(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(w, h)));
                }
                d.requestScan();
                Ok(())
            };
            let _ = tx.send(Event::Started(started));
        });

        let mut paths: Vec<String> = vec![];
        let mut last = Instant::now();
        loop {
            // A page takes a while; a whole stack takes longer, but each page resets the clock.
            let left = Duration::from_secs(180).saturating_sub(last.elapsed());
            match wait(rx, left) {
                Ok(Event::Started(Err(e))) => return Err(ScanError::Other(e)),
                Ok(Event::Page(p)) => {
                    paths.push(p);
                    last = Instant::now();
                    if paths.len() >= MAX_PAGES {
                        break;
                    }
                }
                Ok(Event::Done(err)) => {
                    let pages: Vec<Vec<u8>> =
                        paths.iter().filter_map(|p| std::fs::read(p).ok()).collect();
                    return match (pages.is_empty(), err) {
                        (true, Some(e)) => Err(ScanError::Other(e)),
                        (true, None) if want_feeder => Err(ScanError::NoPaper),
                        (true, None) => Err(ScanError::Other("no pages came back".into())),
                        (false, e) => Ok(Scanned { pages, stopped: e }),
                    };
                }
                Ok(_) => continue,
                Err(e) if paths.is_empty() => return Err(e),
                Err(e) => {
                    let pages = paths.iter().filter_map(|p| std::fs::read(p).ok()).collect();
                    return Ok(Scanned {
                        pages,
                        stopped: Some(e.to_string()),
                    });
                }
            }
        }
        let pages = paths.iter().filter_map(|p| std::fs::read(p).ok()).collect();
        Ok(Scanned {
            pages,
            stopped: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_area_is_letter_within_reach() {
        assert_eq!(scan_area((8.5, 11.7)), (8.5, 11.0));
        assert_eq!(scan_area((8.27, 11.69)), (8.27, 11.0));
        assert_eq!(scan_area((0.0, 0.0)), LETTER);
    }

    #[test]
    fn usb_scanners_are_named_and_marked_local() {
        let s = scanner_for("AB-12", " Canon LiDE 300 ");
        assert_eq!(s.id, "icc:AB-12");
        assert_eq!(s.name, "Canon LiDE 300");
        assert_eq!(s.connection, "This computer");
        assert_eq!(scanner_for("x", "").name, "USB scanner");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn no_image_capture_off_macos() {
        start();
        assert!(found().is_empty());
    }
}
