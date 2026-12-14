//! Scanning from a pretend network scanner: a small HTTP server that answers like an eSCL
//! scanner with a feeder.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use fin_scanner::{escl, ScanError, ScanOptions, Source};

const CAPS: &str = r#"<?xml version="1.0"?><scan:ScannerCapabilities xmlns:scan="s" xmlns:pwg="p">
<pwg:MakeAndModel>Pretend Scanner 9000</pwg:MakeAndModel>
<scan:Platen><pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat></scan:Platen>
<scan:Adf><scan:AdfSimplexInputCaps/><scan:AdfDuplexInputCaps/></scan:Adf>
<scan:XResolution>300</scan:XResolution></scan:ScannerCapabilities>"#;

#[derive(Default)]
struct Script {
    /// Pages the feeder holds.
    pages: Vec<Vec<u8>>,
    /// After this many pages, the feeder jams.
    jam_after: Option<usize>,
    /// Refuse the first N job posts with 503.
    busy_posts: usize,
    /// Answer job posts with 409 (no paper).
    empty: bool,
    /// What the scanner was asked to do.
    settings: Vec<String>,
    served: usize,
    deleted: bool,
}

fn respond(stream: &mut std::net::TcpStream, status: &str, headers: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn serve(script: Script) -> (String, Arc<Mutex<Script>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/eSCL", listener.local_addr().unwrap());
    let state = Arc::new(Mutex::new(script));
    let shared = state.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("").to_string();
            let mut len = 0usize;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).is_err() || h == "\r\n" || h.is_empty() {
                    break;
                }
                if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; len];
            let _ = reader.read_exact(&mut body);
            let mut s = shared.lock().unwrap();
            match (method.as_str(), path.as_str()) {
                ("GET", "/eSCL/ScannerCapabilities") => {
                    respond(&mut stream, "200 OK", "", CAPS.as_bytes())
                }
                ("GET", "/eSCL/ScannerStatus") => {
                    let adf = if s.empty {
                        "ScannerAdfEmpty"
                    } else if s.jam_after.is_some_and(|j| s.served >= j) {
                        "ScannerAdfJam"
                    } else {
                        "ScannerAdfProcessing"
                    };
                    let xml = format!("<scan:ScannerStatus><pwg:State>Idle</pwg:State><scan:AdfState>{adf}</scan:AdfState></scan:ScannerStatus>");
                    respond(&mut stream, "200 OK", "", xml.as_bytes());
                }
                ("POST", "/eSCL/ScanJobs") => {
                    s.settings.push(String::from_utf8_lossy(&body).into_owned());
                    if s.busy_posts > 0 {
                        s.busy_posts -= 1;
                        respond(&mut stream, "503 Service Unavailable", "", b"");
                    } else if s.empty {
                        respond(&mut stream, "409 Conflict", "", b"");
                    } else {
                        respond(
                            &mut stream,
                            "201 Created",
                            "Location: /eSCL/ScanJobs/42\r\n",
                            b"",
                        );
                    }
                }
                ("GET", "/eSCL/ScanJobs/42/NextDocument") => {
                    if s.jam_after.is_some_and(|j| s.served >= j) {
                        respond(&mut stream, "500 Internal Server Error", "", b"");
                    } else if s.served < s.pages.len() {
                        let page = s.pages[s.served].clone();
                        s.served += 1;
                        respond(&mut stream, "200 OK", "Content-Type: image/jpeg\r\n", &page);
                    } else {
                        respond(&mut stream, "404 Not Found", "", b"");
                    }
                }
                ("DELETE", "/eSCL/ScanJobs/42") => {
                    s.deleted = true;
                    respond(&mut stream, "200 OK", "", b"");
                }
                _ => respond(&mut stream, "404 Not Found", "", b""),
            }
        }
    });
    (base, state)
}

fn pages(n: usize) -> Vec<Vec<u8>> {
    (1..=n).map(|i| format!("page {i}").into_bytes()).collect()
}

#[test]
fn finds_out_what_the_scanner_is() {
    let (base, _) = serve(Script::default());
    let s = escl::describe(&base).unwrap();
    assert_eq!(s.name, "Pretend Scanner 9000");
    assert_eq!(s.id, format!("escl:{base}"));
    assert!(s.feeder && s.duplex && s.glass);
    assert_eq!(fin_scanner::scanner_from_id(&s.id).unwrap(), s);
}

#[test]
fn drains_the_whole_feeder_in_order() {
    let (base, state) = serve(Script {
        pages: pages(7),
        ..Script::default()
    });
    let scanner = escl::describe(&base).unwrap();
    let opts = ScanOptions {
        duplex: true,
        ..ScanOptions::default()
    };
    let got = fin_scanner::scan(&scanner, &opts).unwrap();
    assert_eq!(got.pages, pages(7));
    assert_eq!(got.stopped, None);
    let s = state.lock().unwrap();
    assert!(s.settings[0].contains("<pwg:InputSource>Feeder</pwg:InputSource>"));
    assert!(s.settings[0].contains("<scan:Duplex>true</scan:Duplex>"));
}

#[test]
fn the_glass_gives_one_page() {
    let (base, state) = serve(Script {
        pages: pages(3),
        ..Script::default()
    });
    let scanner = escl::describe(&base).unwrap();
    let got = fin_scanner::scan(
        &scanner,
        &ScanOptions {
            source: Source::Glass,
            ..ScanOptions::default()
        },
    )
    .unwrap();
    assert_eq!(got.pages, pages(1));
    let s = state.lock().unwrap();
    assert!(s.settings[0].contains("Platen"));
    assert!(s.deleted, "the job is tidied up");
}

#[test]
fn waits_for_a_busy_scanner() {
    let (base, state) = serve(Script {
        pages: pages(2),
        busy_posts: 2,
        ..Script::default()
    });
    let scanner = escl::describe(&base).unwrap();
    let got = fin_scanner::scan(&scanner, &ScanOptions::default()).unwrap();
    assert_eq!(got.pages.len(), 2);
    assert_eq!(state.lock().unwrap().settings.len(), 3);
}

#[test]
fn an_empty_feeder_says_so() {
    let (base, _) = serve(Script {
        empty: true,
        ..Script::default()
    });
    let scanner = escl::describe(&base).unwrap();
    assert_eq!(
        fin_scanner::scan(&scanner, &ScanOptions::default()),
        Err(ScanError::NoPaper)
    );
}

#[test]
fn a_jam_keeps_the_pages_that_came_through() {
    let (base, _) = serve(Script {
        pages: pages(5),
        jam_after: Some(3),
        ..Script::default()
    });
    let scanner = escl::describe(&base).unwrap();
    let got = fin_scanner::scan(&scanner, &ScanOptions::default()).unwrap();
    assert_eq!(got.pages, pages(3));
    assert_eq!(
        got.stopped.as_deref(),
        Some(ScanError::Jammed.to_string().as_str())
    );
}

#[test]
fn a_scanner_that_is_off_is_unreachable() {
    // Nothing listens on this port.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let base = format!("http://127.0.0.1:{port}/eSCL");
    assert_eq!(escl::describe(&base), Err(ScanError::Unreachable));
}
