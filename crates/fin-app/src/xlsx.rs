//! A small Excel workbook writer with no dependencies: styled headers, money, dates and
//! percents with real number formats, fitted column widths, filters and live total formulas.
//!
//! The file is a zip of a few XML parts, each stored without compression, which every
//! spreadsheet app opens. Text is written as inline strings, so a payee like "=cmd()" is never
//! read as a formula.

use chrono::NaiveDate;

/// One cell. Each kind carries its own look, so callers never deal with style numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// Plain text (bold and filled when it sits in the sheet's header row).
    Text(String),
    /// A plain number with no format.
    Number(f64),
    /// A whole number shown with thousands separators.
    Int(i64),
    /// Money in cents, shown as dollars with negatives in red.
    Money(i64),
    /// A real date, so the spreadsheet can sort and filter by it.
    Date(NaiveDate),
    /// A fraction shown as a percent: 0.05 is "5.0%".
    Percent(f64),
    /// Bold text.
    Bold(String),
    /// A large heading, for the top of a sheet.
    Title(String),
    /// Small grey italic text, for notes and sources.
    Note(String),
    /// The label at the start of a totals row.
    TotalLabel(String),
    /// A totals cell: a live formula (such as "SUM(E2:E9)") with its value worked out here,
    /// so the number shows even in apps that don't recalculate.
    Total { formula: String, cents: i64 },
    /// A money cell worked out by a live formula inside a table row (no totals banding).
    Formula { formula: String, cents: i64 },
    /// Nothing.
    Empty,
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Cell {
        Cell::Text(s.into())
    }
}

/// A named sheet. By default its first row is a header: bold, filled, and frozen in place.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    /// The header row (0-based), or None for a sheet with no header.
    pub header: Option<usize>,
    /// Put sort and filter buttons on the header.
    pub filter: bool,
    /// Column widths in characters; columns not given are sized to fit what they hold.
    pub widths: Vec<f64>,
}

impl Sheet {
    pub fn new(name: impl Into<String>, rows: Vec<Vec<Cell>>) -> Sheet {
        Sheet {
            name: name.into(),
            rows,
            header: Some(0),
            filter: false,
            widths: vec![],
        }
    }

    /// The header is on row `row` (0-based); rows above it are titles and notes.
    pub fn header_at(mut self, row: usize) -> Sheet {
        self.header = Some(row);
        self
    }

    pub fn no_header(mut self) -> Sheet {
        self.header = None;
        self
    }

    pub fn with_filter(mut self) -> Sheet {
        self.filter = true;
        self
    }

    pub fn with_widths(mut self, widths: Vec<f64>) -> Sheet {
        self.widths = widths;
        self
    }
}

/// A formula that adds up column `col` (0-based) over rows `first..=last` (0-based), or "0"
/// when the range is empty.
pub fn sum(col: usize, first: usize, last: usize) -> String {
    if last < first {
        return "0".into();
    }
    let c = column(col);
    format!("SUM({c}{}:{c}{})", first + 1, last + 1)
}

// Style numbers, matching the order of `cellXfs` in `STYLES`.
const S_HEADER: u32 = 1;
const S_MONEY: u32 = 2;
const S_DATE: u32 = 3;
const S_PERCENT: u32 = 4;
const S_BOLD: u32 = 5;
const S_TOTAL_MONEY: u32 = 6;
const S_TOTAL_TEXT: u32 = 7;
const S_TITLE: u32 = 8;
const S_NOTE: u32 = 9;
const S_INT: u32 = 10;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="3"><numFmt numFmtId="164" formatCode="&quot;$&quot;#,##0.00;[Red]\-&quot;$&quot;#,##0.00"/><numFmt numFmtId="165" formatCode="yyyy\-mm\-dd"/><numFmt numFmtId="166" formatCode="0.0%"/></numFmts><fonts count="5"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="16"/><color rgb="FF1C1C1C"/><name val="Calibri"/><family val="2"/></font><font><i/><sz val="10"/><color rgb="FF6B6B6B"/><name val="Calibri"/><family val="2"/></font></fonts><fills count="4"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF1C1C1C"/><bgColor indexed="64"/></patternFill></fill><fill><patternFill patternType="solid"><fgColor rgb="FFF7F3EA"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="3"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style="medium"><color rgb="FFD4A853"/></bottom><diagonal/></border><border><left/><right/><top style="thin"><color rgb="FFD4A853"/></top><bottom style="double"><color rgb="FFD4A853"/></bottom><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="11"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment vertical="center"/></xf><xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="165" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="166" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="0" fontId="2" fillId="0" borderId="0" xfId="0" applyFont="1"/><xf numFmtId="164" fontId="2" fillId="3" borderId="2" xfId="0" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1"/><xf numFmtId="0" fontId="2" fillId="3" borderId="2" xfId="0" applyFont="1" applyFill="1" applyBorder="1"/><xf numFmtId="0" fontId="3" fillId="0" borderId="0" xfId="0" applyFont="1"/><xf numFmtId="0" fontId="4" fillId="0" borderId="0" xfId="0" applyFont="1"/><xf numFmtId="3" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // XML 1.0 has no place for most control characters.
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 => {}
            // Nor for these two non-characters.
            '\u{FFFE}' | '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The most text one cell holds, counted as Excel counts (UTF-16 units).
const CELL_MAX: usize = 32_767;

/// A cell's text, escaped, cut to what a cell holds (Excel refuses a file with more).
fn esc_cell(s: &str) -> String {
    let mut units = 0;
    let end = s
        .char_indices()
        .find(|(_, c)| {
            units += c.len_utf16();
            units > CELL_MAX
        })
        .map_or(s.len(), |(i, _)| i);
    esc(&s[..end])
}

/// "A", "B", ..., "Z", "AA", ...
pub fn column(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// Sheet names: at most 31 characters, none of `[]:*?/\`, unique.
fn sheet_name(raw: &str, taken: &[String]) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| !"[]:*?/\\".contains(*c))
        .take(31)
        .collect();
    let base = if clean.trim().is_empty() {
        "Sheet".to_string()
    } else {
        clean
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        let suffix = format!(" ({n})");
        let keep: String = base.chars().take(31 - suffix.len()).collect();
        name = format!("{keep}{suffix}");
        n += 1;
    }
    name
}

/// Cents as an exact decimal, so 0.1 + 0.2 style float noise never reaches the file.
fn decimal(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// Excel's day number: days since 1899-12-30 (right for every date after February 1900).
fn serial(d: NaiveDate) -> i64 {
    let epoch = NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid epoch");
    (d - epoch).num_days()
}

/// How many characters wide a cell looks, for sizing its column.
fn shown_width(cell: &Cell) -> usize {
    match cell {
        Cell::Text(t) | Cell::Bold(t) | Cell::TotalLabel(t) => {
            t.lines().map(|l| l.chars().count()).max().unwrap_or(0)
        }
        Cell::Number(n) => format!("{n}").len(),
        Cell::Int(n) => format!("{n}").len() + format!("{n}").len() / 3,
        Cell::Money(c) | Cell::Total { cents: c, .. } | Cell::Formula { cents: c, .. } => {
            let digits = (c.unsigned_abs() / 100).to_string().len();
            digits + (digits - 1) / 3 + 5
        }
        Cell::Date(_) => 11,
        Cell::Percent(_) => 7,
        // Titles and notes run on over empty neighbours, so they don't size a column.
        Cell::Title(_) | Cell::Note(_) | Cell::Empty => 0,
    }
}

fn widths(sheet: &Sheet) -> Vec<f64> {
    let cols = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
    (0..cols)
        .map(|c| {
            if let Some(w) = sheet.widths.get(c) {
                return *w;
            }
            let most = sheet
                .rows
                .iter()
                .filter_map(|r| r.get(c))
                .map(shown_width)
                .max()
                .unwrap_or(0);
            (most.clamp(6, 60) + 2) as f64
        })
        .collect()
}

/// The rows the filter covers: the header down to the last row before any totals row.
fn filter_range(sheet: &Sheet) -> Option<String> {
    let h = sheet.header?;
    if !sheet.filter {
        return None;
    }
    let cols = sheet.rows.get(h)?.len();
    if cols == 0 {
        return None;
    }
    let mut last = h;
    for (i, row) in sheet.rows.iter().enumerate().skip(h + 1) {
        if row
            .iter()
            .any(|c| matches!(c, Cell::TotalLabel(_) | Cell::Total { .. }))
        {
            break;
        }
        last = i;
    }
    Some(format!("A{}:{}{}", h + 1, column(cols - 1), last + 1))
}

fn sheet_xml(sheet: &Sheet) -> String {
    let mut x = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><sheetViews><sheetView workbookViewId="0">"#,
    );
    if let Some(h) = sheet.header {
        x.push_str(&format!(
            "<pane ySplit=\"{}\" topLeftCell=\"A{}\" activePane=\"bottomLeft\" state=\"frozen\"/>",
            h + 1,
            h + 2
        ));
    }
    x.push_str("</sheetView></sheetViews>");
    let w = widths(sheet);
    if !w.is_empty() {
        x.push_str("<cols>");
        for (i, w) in w.iter().enumerate() {
            x.push_str(&format!(
                "<col min=\"{n}\" max=\"{n}\" width=\"{w}\" customWidth=\"1\"/>",
                n = i + 1
            ));
        }
        x.push_str("</cols>");
    }
    x.push_str("<sheetData>");
    for (r, row) in sheet.rows.iter().enumerate() {
        let header = sheet.header == Some(r);
        let totals = row
            .iter()
            .any(|c| matches!(c, Cell::TotalLabel(_) | Cell::Total { .. }));
        if header {
            x.push_str(&format!(
                "<row r=\"{}\" ht=\"20\" customHeight=\"1\">",
                r + 1
            ));
        } else if row.iter().any(|c| matches!(c, Cell::Title(_))) {
            x.push_str(&format!(
                "<row r=\"{}\" ht=\"24\" customHeight=\"1\">",
                r + 1
            ));
        } else {
            x.push_str(&format!("<row r=\"{}\">", r + 1));
        }
        for (c, cell) in row.iter().enumerate() {
            let at = format!("{}{}", column(c), r + 1);
            let text = |t: &str, s: u32| {
                format!(
                    "<c r=\"{at}\" s=\"{s}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    esc_cell(t)
                )
            };
            let s = match cell {
                Cell::Text(t) if header => text(t, S_HEADER),
                Cell::Text(t) => format!(
                    "<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    esc_cell(t)
                ),
                Cell::Bold(t) => text(t, if header { S_HEADER } else { S_BOLD }),
                Cell::Title(t) => text(t, S_TITLE),
                Cell::Note(t) => text(t, S_NOTE),
                Cell::TotalLabel(t) => text(t, S_TOTAL_TEXT),
                Cell::Number(n) if n.is_finite() => format!("<c r=\"{at}\"><v>{n}</v></c>"),
                Cell::Number(_) => String::new(),
                Cell::Int(n) => format!("<c r=\"{at}\" s=\"{S_INT}\"><v>{n}</v></c>"),
                Cell::Money(cents) => format!(
                    "<c r=\"{at}\" s=\"{S_MONEY}\"><v>{}</v></c>",
                    decimal(*cents)
                ),
                Cell::Date(d) => format!("<c r=\"{at}\" s=\"{S_DATE}\"><v>{}</v></c>", serial(*d)),
                Cell::Percent(p) if p.is_finite() => {
                    format!("<c r=\"{at}\" s=\"{S_PERCENT}\"><v>{p}</v></c>")
                }
                Cell::Percent(_) => String::new(),
                Cell::Total { formula, cents } => format!(
                    "<c r=\"{at}\" s=\"{S_TOTAL_MONEY}\"><f>{}</f><v>{}</v></c>",
                    esc(formula),
                    decimal(*cents)
                ),
                Cell::Formula { formula, cents } => format!(
                    "<c r=\"{at}\" s=\"{S_MONEY}\"><f>{}</f><v>{}</v></c>",
                    esc(formula),
                    decimal(*cents)
                ),
                Cell::Empty if header => format!("<c r=\"{at}\" s=\"{S_HEADER}\"/>"),
                Cell::Empty if totals => format!("<c r=\"{at}\" s=\"{S_TOTAL_TEXT}\"/>"),
                Cell::Empty => String::new(),
            };
            x.push_str(&s);
        }
        x.push_str("</row>");
    }
    x.push_str("</sheetData>");
    if let Some(range) = filter_range(sheet) {
        x.push_str(&format!("<autoFilter ref=\"{range}\"/>"));
    }
    x.push_str(
        "<pageMargins left=\"0.5\" right=\"0.5\" top=\"0.75\" bottom=\"0.75\" header=\"0.3\" footer=\"0.3\"/>",
    );
    x.push_str("<pageSetup orientation=\"landscape\" fitToWidth=\"1\" fitToHeight=\"0\"/>");
    x.push_str("</worksheet>");
    x
}

/// `'Sheet name'!$A$1:$G$9`, as a defined name needs it.
fn absolute(name: &str, range: &str) -> String {
    let abs: String = range
        .split(':')
        .map(|r| {
            let split = r.find(|c: char| c.is_ascii_digit()).unwrap_or(r.len());
            format!("${}${}", &r[..split], &r[split..])
        })
        .collect::<Vec<_>>()
        .join(":");
    format!("'{}'!{abs}", name.replace('\'', "''"))
}

/// The workbook's bytes.
pub fn workbook(sheets: &[Sheet]) -> Vec<u8> {
    let mut names: Vec<String> = Vec::new();
    for s in sheets {
        let n = sheet_name(&s.name, &names);
        names.push(n);
    }
    if names.is_empty() {
        names.push("Sheet".into());
    }
    let mut types = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
    );
    let mut book = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>"#,
    );
    let mut rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    let mut defined = String::new();
    let empty = Sheet::new("Sheet", vec![]).no_header();
    for (i, name) in names.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
        book.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>",
            esc(name)
        ));
        rels.push_str(&format!(
            "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>"
        ));
        let sheet = sheets.get(i).unwrap_or(&empty);
        if let Some(range) = filter_range(sheet) {
            defined.push_str(&format!(
                "<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{i}\" hidden=\"1\">{}</definedName>",
                esc(&absolute(name, &range))
            ));
        }
        parts.push((
            format!("xl/worksheets/sheet{n}.xml"),
            sheet_xml(sheet).into_bytes(),
        ));
    }
    let styles_id = names.len() + 1;
    rels.push_str(&format!(
        "<Relationship Id=\"rId{styles_id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>"
    ));
    types.push_str("</Types>");
    book.push_str("</sheets>");
    if !defined.is_empty() {
        book.push_str(&format!("<definedNames>{defined}</definedNames>"));
    }
    // Totals are live formulas: work them out again on open in case the file was edited.
    book.push_str("<calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>");
    rels.push_str("</Relationships>");
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    let mut all = vec![
        ("[Content_Types].xml".to_string(), types.into_bytes()),
        ("_rels/.rels".to_string(), root_rels.as_bytes().to_vec()),
        ("xl/workbook.xml".to_string(), book.into_bytes()),
        ("xl/_rels/workbook.xml.rels".to_string(), rels.into_bytes()),
        ("xl/styles.xml".to_string(), STYLES.as_bytes().to_vec()),
    ];
    all.extend(parts);
    zip_stored(&all)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// A zip archive with every entry stored (no compression).
pub(crate) fn zip_stored(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    // 1980-01-01 00:00, the earliest zip time; spreadsheet apps ignore it.
    let (time, date) = (0u16, (1 << 5) | 1u16);
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let n = name.as_bytes();
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&time.to_le_bytes());
        out.extend_from_slice(&date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(n.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(n);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // made by
        central.extend_from_slice(&20u16.to_le_bytes()); // needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&time.to_le_bytes());
        central.extend_from_slice(&date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 8]); // extra and comment lengths, disk, internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(n);
    }
    let start = out.len() as u32;
    let len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]); // disk numbers
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn columns_run_past_z() {
        assert_eq!(column(0), "A");
        assert_eq!(column(25), "Z");
        assert_eq!(column(26), "AA");
        assert_eq!(column(27), "AB");
        assert_eq!(column(701), "ZZ");
        assert_eq!(column(702), "AAA");
    }

    #[test]
    fn sheet_names_are_cleaned_shortened_and_unique() {
        assert_eq!(
            sheet_name("By category: 2026/27", &[]),
            "By category 202627"
        );
        let long = "x".repeat(40);
        assert_eq!(sheet_name(&long, &[]).chars().count(), 31);
        let taken = vec!["Data".to_string()];
        assert_eq!(sheet_name("data", &taken), "data (2)");
        assert_eq!(sheet_name("", &[]), "Sheet");
    }

    #[test]
    fn text_is_escaped_and_never_a_formula() {
        let x = sheet_xml(&Sheet::new(
            "T",
            vec![vec![
                Cell::Text("=cmd()&<b>\u{1}".into()),
                Cell::Number(-12.5),
                Cell::Number(f64::NAN),
            ]],
        ));
        assert!(x.contains("<t xml:space=\"preserve\">=cmd()&amp;&lt;b&gt;</t>"));
        assert!(x.contains("<c r=\"B1\"><v>-12.5</v></c>"));
        assert!(!x.contains("C1"));
        assert!(!x.contains("<f>"));
    }

    #[test]
    fn characters_xml_forbids_are_dropped() {
        assert_eq!(esc("a\u{FFFE}b\u{FFFF}c\u{FFFD}"), "abc\u{FFFD}");
    }

    #[test]
    fn long_text_is_cut_to_what_a_cell_holds() {
        let x = sheet_xml(&Sheet::new(
            "T",
            vec![vec![
                Cell::Text("a".repeat(40_000)),
                Cell::Bold(format!("{}\u{1F600}", "b".repeat(32_766))),
            ]],
        ));
        assert!(
            x.contains(&format!(">{}</t>", "a".repeat(32_767))),
            "cut to 32,767"
        );
        assert!(!x.contains(&"a".repeat(32_768)));
        // An emoji counts twice in Excel's limit, so it doesn't fit after 32,766 letters.
        assert!(x.contains(&format!(">{}</t>", "b".repeat(32_766))));
    }

    #[test]
    fn money_is_an_exact_decimal_with_the_money_format() {
        assert_eq!(decimal(0), "0.00");
        assert_eq!(decimal(-5), "-0.05");
        assert_eq!(decimal(123_456_789), "1234567.89");
        assert_eq!(decimal(i64::MIN + 1).chars().next(), Some('-'));
        let x = sheet_xml(&Sheet::new("T", vec![vec![], vec![Cell::Money(-1999)]]));
        assert!(x.contains("<c r=\"A2\" s=\"2\"><v>-19.99</v></c>"), "{x}");
    }

    #[test]
    fn dates_are_real_excel_day_numbers() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(serial(d(1900, 3, 1)), 61);
        assert_eq!(serial(d(2026, 1, 1)), 46023);
        let x = sheet_xml(&Sheet::new(
            "T",
            vec![vec![], vec![Cell::Date(d(2026, 1, 1))]],
        ));
        assert!(x.contains("<c r=\"A2\" s=\"3\"><v>46023</v></c>"));
    }

    #[test]
    fn the_header_is_styled_and_frozen_below_any_title_rows() {
        let sheet = Sheet::new(
            "T",
            vec![
                vec![Cell::Title("Accounts".into())],
                vec![Cell::Note("As of today".into())],
                vec![
                    Cell::text("Name"),
                    Cell::Empty,
                    Cell::Bold("Balance".into()),
                ],
            ],
        )
        .header_at(2);
        let x = sheet_xml(&sheet);
        assert!(x.contains("<pane ySplit=\"3\" topLeftCell=\"A4\""));
        assert!(x.contains("<c r=\"A1\" s=\"8\""));
        assert!(x.contains("<c r=\"A2\" s=\"9\""));
        assert!(x.contains("<c r=\"A3\" s=\"1\""));
        assert!(x.contains("<c r=\"B3\" s=\"1\"/>"));
        assert!(x.contains("<c r=\"C3\" s=\"1\""));
        let none = sheet_xml(&Sheet::new("T", vec![vec![Cell::text("a")]]).no_header());
        assert!(!none.contains("pane"));
        assert!(!none.contains("s=\"1\""));
    }

    #[test]
    fn totals_are_live_formulas_with_their_value_and_stay_out_of_the_filter() {
        assert_eq!(sum(4, 1, 8), "SUM(E2:E9)");
        assert_eq!(sum(0, 3, 2), "0");
        let sheet = Sheet::new(
            "T",
            vec![
                vec![Cell::text("Payee"), Cell::text("Amount")],
                vec![Cell::text("a"), Cell::Money(150)],
                vec![Cell::text("b"), Cell::Money(250)],
                vec![
                    Cell::TotalLabel("Total".into()),
                    Cell::Total {
                        formula: sum(1, 1, 2),
                        cents: 400,
                    },
                ],
            ],
        )
        .with_filter();
        let x = sheet_xml(&sheet);
        assert!(
            x.contains("<c r=\"B4\" s=\"6\"><f>SUM(B2:B3)</f><v>4.00</v></c>"),
            "{x}"
        );
        assert!(x.contains("<c r=\"A4\" s=\"7\""));
        let banded = sheet_xml(
            &Sheet::new(
                "T",
                vec![vec![Cell::TotalLabel("Total".into()), Cell::Empty]],
            )
            .no_header(),
        );
        assert!(
            banded.contains("<c r=\"B1\" s=\"7\"/>"),
            "the whole totals row is banded"
        );
        assert!(x.contains("<autoFilter ref=\"A1:B3\"/>"));
        let row = sheet_xml(
            &Sheet::new(
                "T",
                vec![vec![Cell::Formula {
                    formula: "A1+B1".into(),
                    cents: 5,
                }]],
            )
            .no_header(),
        );
        assert!(row.contains("<c r=\"A1\" s=\"2\"><f>A1+B1</f><v>0.05</v></c>"));
        assert!(x.contains("<pageSetUpPr fitToPage=\"1\"/>"));
        assert_eq!(absolute("Bob's", "A1:B3"), "'Bob''s'!$A$1:$B$3");
    }

    #[test]
    fn columns_are_sized_to_fit_unless_given() {
        let sheet = Sheet::new(
            "T",
            vec![
                vec![
                    Cell::text("Name"),
                    Cell::text("Amount"),
                    Cell::Title("A very long title that spans".into()),
                ],
                vec![
                    Cell::text("x".repeat(100)),
                    Cell::Money(123_456_789),
                    Cell::Empty,
                ],
            ],
        );
        assert_eq!(widths(&sheet), vec![62.0, 16.0, 8.0]);
        assert_eq!(
            widths(&sheet.clone().with_widths(vec![30.0])),
            vec![30.0, 16.0, 8.0]
        );
    }

    #[test]
    fn the_zip_lists_every_part_with_its_size_and_crc() {
        let book = workbook(&[Sheet::new("T", vec![vec![Cell::Text("a".into())]])]);
        assert_eq!(&book[..4], b"PK\x03\x04");
        // End of central directory: 6 entries.
        let end = book.len() - 22;
        assert_eq!(&book[end..end + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([book[end + 10], book[end + 11]]), 6);
        // Walk the local headers and check each stored entry's CRC.
        let mut at = 0;
        let mut names = Vec::new();
        while book[at..at + 4] == *b"PK\x03\x04" {
            let rd16 = |i: usize| u16::from_le_bytes([book[i], book[i + 1]]) as usize;
            let rd32 =
                |i: usize| u32::from_le_bytes([book[i], book[i + 1], book[i + 2], book[i + 3]]);
            let crc = rd32(at + 14);
            let size = rd32(at + 18) as usize;
            let nlen = rd16(at + 26);
            let name = String::from_utf8(book[at + 30..at + 30 + nlen].to_vec()).unwrap();
            let data = &book[at + 30 + nlen..at + 30 + nlen + size];
            assert_eq!(crc32(data), crc, "{name}");
            names.push(name);
            at += 30 + nlen + size;
        }
        // The central directory starts where the end record says and its entries, walked by
        // their own lengths, end exactly at the end record.
        let rd32 = |i: usize| u32::from_le_bytes([book[i], book[i + 1], book[i + 2], book[i + 3]]);
        let rd16 = |i: usize| u16::from_le_bytes([book[i], book[i + 1]]) as usize;
        let mut c = rd32(end + 16) as usize;
        assert_eq!(c, at);
        for name in &names {
            assert_eq!(&book[c..c + 4], b"PK\x01\x02");
            let nlen = rd16(c + 28);
            let extra = rd16(c + 30);
            let comment = rd16(c + 32);
            assert_eq!(&book[c + 46..c + 46 + nlen], name.as_bytes());
            c += 46 + nlen + extra + comment;
        }
        assert_eq!(c, end);
        assert_eq!(
            names,
            [
                "[Content_Types].xml",
                "_rels/.rels",
                "xl/workbook.xml",
                "xl/_rels/workbook.xml.rels",
                "xl/styles.xml",
                "xl/worksheets/sheet1.xml"
            ]
        );
    }
}
