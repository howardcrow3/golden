//! Reports saved straight to PDF (PLAT-10): the plan report, a month's summary or the tax
//! estimate, laid out here so no browser or print dialog is needed.
//!
//! The UI sends a simple document (headings, paragraphs, tables); this lays it out on US Letter
//! pages in Helvetica, one of the fonts every PDF reader has, so nothing is embedded. Tables
//! repeat their header on each new page and number columns are right-aligned.
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const PAGE_W: f32 = 612.0;
const PAGE_H: f32 = 792.0;
const MARGIN: f32 = 54.0;
const MAX_BLOCKS: usize = 2_000;
const MAX_ROWS: usize = 5_000;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PdfDoc {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Block {
    Heading {
        text: String,
    },
    Paragraph {
        text: String,
    },
    /// A headline figure, set large.
    Big {
        text: String,
    },
    /// Small grey print, for assumptions and the not-advice line.
    Note {
        text: String,
    },
    /// The first column is left-aligned, the rest right-aligned.
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
}

/// Helvetica widths (per 1000 units) for ASCII 32 to 126.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// One character in WinAnsi, the encoding the standard fonts use. Others become "?".
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '€' => 0x80,
        '‚' => 0x82,
        '„' => 0x84,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '−' => b'-',
        '\t' | '\n' | '\r' => b' ',
        _ => b'?',
    }
}

fn encode(text: &str) -> Vec<u8> {
    text.chars().map(win_ansi).collect()
}

/// Width of `text` in points at `size`. Bold runs about 5% wider.
pub fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    let units: u32 = encode(text)
        .iter()
        .map(|b| match b {
            32..=126 => WIDTHS[(*b - 32) as usize] as u32,
            0x97 => 1000,
            0x85 => 1000,
            _ => 556,
        })
        .sum();
    units as f32 / 1000.0 * size * if bold { 1.05 } else { 1.0 }
}

/// Break `text` into lines no wider than `width`.
pub fn wrap(text: &str, size: f32, bold: bool, width: f32) -> Vec<String> {
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, bold) <= width || line.is_empty() {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    lines
}

/// Shorten `text` with "…" until it fits.
fn fit(text: &str, size: f32, bold: bool, width: f32) -> String {
    if text_width(text, size, bold) <= width {
        return text.to_string();
    }
    let mut s: String = text.to_string();
    while !s.is_empty() && text_width(&format!("{s}…"), size, bold) > width {
        s.pop();
    }
    format!("{s}…")
}

struct Writer {
    pages: Vec<Vec<Operation>>,
    y: f32,
}

impl Writer {
    fn new() -> Self {
        Writer {
            pages: vec![vec![]],
            y: PAGE_H - MARGIN,
        }
    }
    fn ops(&mut self) -> &mut Vec<Operation> {
        self.pages.last_mut().expect("a page")
    }
    fn new_page(&mut self) {
        self.pages.push(vec![]);
        self.y = PAGE_H - MARGIN;
    }
    /// Start a new page unless `h` more points fit above the footer.
    fn room(&mut self, h: f32) -> bool {
        if self.y - h < MARGIN + 18.0 {
            self.new_page();
            return true;
        }
        false
    }
    fn text(&mut self, x: f32, text: &str, size: f32, bold: bool, grey: bool) {
        let y = self.y;
        let g = if grey { 0.4 } else { 0.13 };
        let ops = self.ops();
        ops.push(Operation::new("rg", vec![g.into(), g.into(), g.into()]));
        ops.push(Operation::new("BT", vec![]));
        ops.push(Operation::new(
            "Tf",
            vec![if bold { "F2" } else { "F1" }.into(), size.into()],
        ));
        ops.push(Operation::new("Td", vec![x.into(), y.into()]));
        ops.push(Operation::new(
            "Tj",
            vec![Object::String(encode(text), lopdf::StringFormat::Literal)],
        ));
        ops.push(Operation::new("ET", vec![]));
    }
    fn rule(&mut self, y: f32) {
        let ops = self.ops();
        ops.push(Operation::new(
            "RG",
            vec![0.85.into(), 0.85.into(), 0.85.into()],
        ));
        ops.push(Operation::new("w", vec![0.5.into()]));
        ops.push(Operation::new("m", vec![MARGIN.into(), y.into()]));
        ops.push(Operation::new(
            "l",
            vec![(PAGE_W - MARGIN).into(), y.into()],
        ));
        ops.push(Operation::new("S", vec![]));
    }
    fn lines(&mut self, text: &str, size: f32, bold: bool, grey: bool, after: f32) {
        let width = PAGE_W - 2.0 * MARGIN;
        for line in wrap(text, size, bold, width) {
            self.room(size * 1.4);
            self.y -= size * 1.15;
            self.text(MARGIN, &line, size, bold, grey);
            self.y -= size * 0.25;
        }
        self.y -= after;
    }
    fn table(&mut self, columns: &[String], rows: &[Vec<String>]) {
        let n = columns
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0));
        if n == 0 {
            return;
        }
        let size = 9.5;
        let width = PAGE_W - 2.0 * MARGIN;
        let gap = 10.0;
        // Each column as wide as its widest cell, scaled down to fit the page.
        let mut w = vec![0f32; n];
        for (i, c) in columns.iter().enumerate() {
            w[i] = w[i].max(text_width(c, size, true));
        }
        for r in rows {
            for (i, c) in r.iter().enumerate().take(n) {
                w[i] = w[i].max(text_width(c, size, false));
            }
        }
        let total: f32 = w.iter().sum::<f32>() + gap * (n as f32 - 1.0);
        if total > width {
            let scale = (width - gap * (n as f32 - 1.0)) / w.iter().sum::<f32>();
            w.iter_mut().for_each(|x| *x *= scale);
        } else {
            // Spare room is shared out, so short tables still span the page.
            let extra = (width - total) / n as f32;
            w.iter_mut().for_each(|x| *x += extra);
        }
        // One row of cells: the first left-aligned, the rest right-aligned.
        let cells = |me: &mut Writer, row: &[String], bold: bool, grey: bool| {
            let mut x = MARGIN;
            for (i, wi) in w.iter().copied().enumerate() {
                let t = fit(row.get(i).map(String::as_str).unwrap_or(""), size, bold, wi);
                let tx = if i == 0 {
                    x
                } else {
                    x + wi - text_width(&t, size, bold)
                };
                me.text(tx, &t, size, bold, grey);
                x += wi + gap;
            }
        };
        let header = |me: &mut Writer| {
            me.y -= size * 1.3;
            cells(me, columns, true, true);
            me.y -= size * 0.45;
            me.rule(me.y);
        };
        self.room(size * 4.0);
        header(self);
        for r in rows {
            if self.room(size * 1.6) {
                header(self);
            }
            self.y -= size * 1.35;
            cells(self, r, false, false);
            self.y -= size * 0.35;
        }
        self.y -= 10.0;
    }
}

/// Lay the document out and return the PDF's bytes.
pub fn render(doc: &PdfDoc) -> Result<Vec<u8>, String> {
    if doc.blocks.len() > MAX_BLOCKS {
        return Err("That report is too long to save as a PDF.".into());
    }
    let mut w = Writer::new();
    w.lines(doc.title.trim(), 20.0, true, false, 2.0);
    if !doc.subtitle.trim().is_empty() {
        w.lines(doc.subtitle.trim(), 10.5, false, true, 8.0);
    }
    for b in &doc.blocks {
        match b {
            Block::Heading { text } => {
                w.room(40.0);
                w.y -= 6.0;
                w.lines(text, 13.0, true, false, 2.0);
            }
            Block::Paragraph { text } => w.lines(text, 10.5, false, false, 6.0),
            Block::Big { text } => w.lines(text, 18.0, true, false, 6.0),
            Block::Note { text } => w.lines(text, 8.5, false, true, 6.0),
            Block::Table { columns, rows } => {
                if rows.len() > MAX_ROWS {
                    return Err("That table is too long to save as a PDF.".into());
                }
                w.table(columns, rows)
            }
        }
    }

    let mut pdf = Document::with_version("1.5");
    let pages_id = pdf.new_object_id();
    let font = |name: &str| {
        dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => name.to_string(),
            "Encoding" => "WinAnsiEncoding",
        }
    };
    let f1 = pdf.add_object(font("Helvetica"));
    let f2 = pdf.add_object(font("Helvetica-Bold"));
    let resources = pdf.add_object(dictionary! {
        "Font" => dictionary! { "F1" => f1, "F2" => f2 },
    });
    let count = w.pages.len();
    let mut kids = vec![];
    for (i, mut ops) in std::mem::take(&mut w.pages).into_iter().enumerate() {
        // Footer: title and page number.
        let mut foot = Writer {
            pages: vec![vec![]],
            y: MARGIN - 6.0,
        };
        let left = fit(doc.title.trim(), 8.0, false, 300.0);
        foot.text(MARGIN, &left, 8.0, false, true);
        let page = format!("Page {} of {count}", i + 1);
        foot.text(
            PAGE_W - MARGIN - text_width(&page, 8.0, false),
            &page,
            8.0,
            false,
            true,
        );
        ops.extend(foot.pages.remove(0));
        let content = Content { operations: ops }
            .encode()
            .map_err(|e| e.to_string())?;
        let content_id = pdf.add_object(Stream::new(dictionary! {}, content));
        let page_id = pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources,
            "MediaBox" => vec![0.into(), 0.into(), PAGE_W.into(), PAGE_H.into()],
        });
        kids.push(Object::Reference(page_id));
    }
    pdf.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count as i64,
        }),
    );
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    pdf.trailer.set("Root", catalog);
    let info = pdf.add_object(dictionary! {
        "Title" => Object::string_literal(encode(doc.title.trim())),
        "Producer" => Object::string_literal("Golden"),
    });
    pdf.trailer.set("Info", info);
    pdf.compress();
    let mut out = vec![];
    pdf.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Lay out `doc` and save it into `dir` as `<stem>.pdf`, numbering the name if it exists.
pub fn save_pdf(dir: &Path, stem: &str, doc: &PdfDoc) -> Result<PathBuf, String> {
    let bytes = render(doc)?;
    crate::report::save_bytes(dir, stem, "pdf", &bytes)
}
