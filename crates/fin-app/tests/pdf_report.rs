use fin_app::pdf_report::{render, save_pdf, text_width, wrap, Block, PdfDoc};

fn doc(rows: usize) -> PdfDoc {
    PdfDoc {
        title: "Golden retirement plan".into(),
        subtitle: "Prepared December 13, 2026".into(),
        blocks: vec![
            Block::Big {
                text: "86% chance the money lasts to 95".into(),
            },
            Block::Paragraph {
                text: "Middle outcome $1,200,000 at the end — a rough decade leaves $310,000."
                    .into(),
            },
            Block::Heading {
                text: "Year by year".into(),
            },
            Block::Table {
                columns: vec![
                    "Year".into(),
                    "Age".into(),
                    "Balance".into(),
                    "Spending".into(),
                ],
                rows: (0..rows)
                    .map(|i| {
                        vec![
                            (2027 + i).to_string(),
                            (60 + i).to_string(),
                            "$1,234,567".into(),
                            "$80,000".into(),
                        ]
                    })
                    .collect(),
            },
            Block::Note {
                text: "These are estimates, not advice.".into(),
            },
        ],
    }
}

fn pages(bytes: &[u8]) -> usize {
    lopdf::Document::load_mem(bytes).unwrap().get_pages().len()
}

#[test]
fn a_short_report_is_one_valid_page() {
    let bytes = render(&doc(10)).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.5"));
    assert_eq!(pages(&bytes), 1);
    let d = lopdf::Document::load_mem(&bytes).unwrap();
    let text = d.extract_text(&[1]).unwrap();
    assert!(text.contains("Golden retirement plan"), "{text}");
    assert!(text.contains("Year by year"));
    assert!(text.contains("Page 1 of 1"));
}

#[test]
fn long_tables_flow_onto_more_pages_with_the_header_again() {
    let bytes = render(&doc(150)).unwrap();
    let n = pages(&bytes);
    assert!(n >= 3, "{n} pages");
    let d = lopdf::Document::load_mem(&bytes).unwrap();
    let last = d.extract_text(&[n as u32]).unwrap();
    assert!(last.contains("Balance"), "header repeats: {last}");
    assert!(last.contains(&format!("Page {n} of {n}")));
}

#[test]
fn text_wraps_and_measures() {
    assert!((text_width("0", 10.0, false) - 5.56).abs() < 0.01);
    let long = "word ".repeat(80);
    let lines = wrap(&long, 10.0, false, 200.0);
    assert!(lines.len() > 5);
    assert!(lines.iter().all(|l| text_width(l, 10.0, false) <= 200.0));
}

#[test]
fn saves_into_the_folder_with_a_safe_numbered_name() {
    let dir = std::env::temp_dir().join(format!("golden-pdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let a = save_pdf(&dir, "../Plan 2026", &doc(3)).unwrap();
    let b = save_pdf(&dir, "../Plan 2026", &doc(3)).unwrap();
    assert_eq!(a.file_name().unwrap(), "Plan 2026.pdf");
    assert_eq!(b.file_name().unwrap(), "Plan 2026 (2).pdf");
    assert_eq!(a.parent().unwrap(), dir);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_ui_document_shape_parses() {
    let d: PdfDoc = serde_json::from_str(
        r#"{"title":"Tax","blocks":[{"type":"heading","text":"Federal"},{"type":"table","columns":["",""],"rows":[["Tax","$1"]]}]}"#,
    )
    .unwrap();
    assert_eq!(d.blocks.len(), 2);
    assert!(render(&d).is_ok());
}
