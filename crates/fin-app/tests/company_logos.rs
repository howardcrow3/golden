use fin_app::company_logos::IconFetch;
use fin_app::App;
use std::cell::RefCell;

#[derive(Default)]
struct Fake(RefCell<Vec<String>>);
impl IconFetch for Fake {
    fn get(&self, url: &str, _limit: usize) -> Result<(u16, String, Vec<u8>), String> {
        self.0.borrow_mut().push(url.to_string());
        Ok(match url {
            "https://chase.com/" => (
                200,
                "text/html".into(),
                br#"<link rel="apple-touch-icon" href="/touch.png">"#.to_vec(),
            ),
            "https://chase.com/touch.png" => (200, "image/png".into(), b"\x89PNGchase".to_vec()),
            "https://netflix.com/favicon.ico" => (200, "image/x-icon".into(), vec![0, 0, 1, 0, 9]),
            _ => (404, "text/html".into(), b"<html>not found</html>".to_vec()),
        })
    }
}

fn keys(k: &[&str]) -> Vec<String> {
    k.iter().map(|s| s.to_string()).collect()
}

#[test]
fn nothing_is_fetched_while_off() {
    let app = App::in_memory().unwrap();
    let f = Fake::default();
    assert!(!app.company_logos_on().unwrap());
    assert!(app
        .download_company_logos(&f, &keys(&["chase"]))
        .unwrap()
        .is_empty());
    assert!(f.0.borrow().is_empty());
    let c = app.connections().unwrap();
    assert!(c.private);
    assert!(c
        .items
        .iter()
        .any(|i| i.name == "Company logos" && !i.in_use));
}

#[test]
fn turned_on_it_keeps_each_companys_icon_and_ends_private_mode() {
    let app = App::in_memory().unwrap();
    let f = Fake::default();
    app.set_company_logos(true).unwrap();
    let added = app
        .download_company_logos(&f, &keys(&["chase", "netflix", "not-a-brand", "verizon"]))
        .unwrap();
    let got: Vec<_> = added
        .iter()
        .map(|l| (l.key.as_str(), l.image.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("chase", "data:image/png;base64,iVBOR2NoYXNl"),
            ("netflix", "data:image/x-icon;base64,AAABAAk="),
        ]
    );
    // Only the brands' own sites were asked; an unknown key goes nowhere.
    assert!(f
        .0
        .borrow()
        .iter()
        .all(|u| u.starts_with("https://chase.com/")
            || u.starts_with("https://netflix.com/")
            || u.starts_with("https://verizon.com/")));
    assert_eq!(app.company_logo_images().unwrap().len(), 2);
    // Asked once: kept pictures and recent misses are not fetched again.
    let before = f.0.borrow().len();
    assert!(app
        .download_company_logos(&f, &keys(&["chase", "verizon"]))
        .unwrap()
        .is_empty());
    assert_eq!(f.0.borrow().len(), before);
    let c = app.connections().unwrap();
    assert!(!c.private);
    assert!(c
        .items
        .iter()
        .any(|i| i.name == "Company logos" && i.in_use));
}

#[test]
fn turning_it_off_deletes_the_pictures() {
    let app = App::in_memory().unwrap();
    app.set_company_logos(true).unwrap();
    app.download_company_logos(&Fake::default(), &keys(&["chase"]))
        .unwrap();
    app.set_company_logos(false).unwrap();
    app.set_company_logos(true).unwrap();
    assert!(app.company_logo_images().unwrap().is_empty());
}
