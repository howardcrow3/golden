use fin_app::App;
use std::path::Path;

const OCT: &str =
    "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/31/2026,NETFLIX.COM,-15.49\n";
const NOV: &str = "Date,Description,Amount\n11/02/2026,ACME PAYROLL,5000.00\n";

fn app(root: &Path) -> App {
    App::in_memory()
        .unwrap()
        .with_library(Some(root.to_path_buf()))
}

#[test]
fn the_original_is_filed_by_account_and_year_with_its_statement_date() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let r = app
        .import_file(
            "download (3).csv",
            OCT.as_bytes(),
            "Chase Checking",
            "checking",
        )
        .unwrap();
    assert_eq!(
        r.filed_as.as_deref(),
        Some("Statements/Chase Checking/2026/2026-10-31 Chase Checking statement.csv")
    );
    assert_eq!(r.period_end.as_deref(), Some("2026-10-31"));
    assert_eq!(
        std::fs::read(dir.path().join(r.filed_as.unwrap())).unwrap(),
        OCT.as_bytes()
    );
}

#[test]
fn importing_the_same_file_again_files_nothing_new() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.import_file("a.csv", OCT.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    let again = app
        .import_file("a.csv", OCT.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    assert_eq!(again.added, 0);
    assert!(again.filed_as.is_none());
    let files: Vec<_> = std::fs::read_dir(dir.path().join("Statements/Chase Checking/2026"))
        .unwrap()
        .collect();
    assert_eq!(files.len(), 1);
}

#[test]
fn two_different_files_for_the_same_month_get_numbered_names() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let a = app
        .import_file("a.csv", OCT.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    let more = "Date,Description,Amount\n10/15/2026,SHELL OIL,-40.00\n10/20/2026,TRADER JOES,-20.00\n10/31/2026,CAFE,-3.00\n";
    let b = app
        .import_file("b.csv", more.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    assert_ne!(a.filed_as, b.filed_as);
    assert!(b.filed_as.unwrap().ends_with("(2).csv"));
}

#[test]
fn different_accounts_and_months_land_in_their_own_folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.import_file("a.csv", OCT.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    let v = app
        .import_file("b.csv", NOV.as_bytes(), "Visa", "credit")
        .unwrap();
    assert_eq!(
        v.filed_as.as_deref(),
        Some("Statements/Visa/2026/2026-11-02 Visa Credit card statement.csv")
    );
}

#[test]
fn a_bad_file_files_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    assert!(app
        .import_file("x.csv", b"hello,world\n1,2\n", "X", "checking")
        .is_err());
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
}

#[test]
fn without_a_library_import_still_works() {
    let mut app = App::in_memory().unwrap();
    let r = app
        .import_file("a.csv", OCT.as_bytes(), "Chase Checking", "checking")
        .unwrap();
    assert_eq!(r.added, 2);
    assert!(r.filed_as.is_none());
}

#[test]
fn statements_filed_the_old_way_move_into_the_golden_folder_once() {
    let old = tempfile::tempdir().unwrap();
    let golden = tempfile::tempdir().unwrap();
    let put = |rel: &str, body: &str| {
        let p = old.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    put(
        "2026/Checking/2026-10 Chase Checking 4821 statement.csv",
        "a",
    );
    put(
        "2026/Credit card/2026-11 Visa Credit card statement (2).csv",
        "b",
    );
    put("2025/Savings/notes.txt", "c");
    let app = app(golden.path());
    assert_eq!(app.adopt_old_statements(old.path()).unwrap(), 3);
    let g = golden.path();
    assert_eq!(
        std::fs::read_to_string(
            g.join("Statements/Chase Checking/2026/2026-10 Chase Checking 4821 statement.csv")
        )
        .unwrap(),
        "a"
    );
    assert!(g
        .join("Statements/Visa Credit card/2026/2026-11 Visa Credit card statement (2).csv")
        .exists());
    assert!(g.join("Statements/Earlier/2025/notes.txt").exists());
    assert!(!old.path().exists(), "the emptied old folder is removed");
    // Only once.
    put("2026/Checking/late.csv", "d");
    assert_eq!(app.adopt_old_statements(old.path()).unwrap(), 0);
}

#[test]
fn a_folder_the_person_chose_is_left_alone() {
    let old = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(old.path().join("2026/Checking")).unwrap();
    std::fs::write(old.path().join("2026/Checking/x.csv"), "x").unwrap();
    let golden = tempfile::tempdir().unwrap();
    let chosen = tempfile::tempdir().unwrap();
    let mut app = app(golden.path());
    app.set_library_folder(&chosen.path().to_string_lossy())
        .unwrap();
    assert_eq!(app.adopt_old_statements(old.path()).unwrap(), 0);
    assert!(old.path().join("2026/Checking/x.csv").exists());
}

#[test]
fn the_same_file_already_in_the_golden_folder_is_not_copied_twice() {
    let old = tempfile::tempdir().unwrap();
    let golden = tempfile::tempdir().unwrap();
    let rel = "2026/Checking/2026-10 Chase Checking statement.csv";
    std::fs::create_dir_all(old.path().join("2026/Checking")).unwrap();
    std::fs::write(old.path().join(rel), "same").unwrap();
    let target = golden
        .path()
        .join("Statements/Chase Checking/2026/2026-10 Chase Checking statement.csv");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "same").unwrap();
    let app = app(golden.path());
    assert_eq!(app.adopt_old_statements(old.path()).unwrap(), 1);
    let n = std::fs::read_dir(target.parent().unwrap()).unwrap().count();
    assert_eq!(n, 1);
}

#[test]
fn the_golden_folder_is_in_documents() {
    let docs = Path::new("/home/me/Documents");
    assert_eq!(
        fin_app::library::golden_root(Some(docs), Path::new("/data")),
        docs.join("Golden")
    );
    assert_eq!(
        fin_app::library::golden_root(None, Path::new("/data")),
        Path::new("/data").join("Golden")
    );
}
