//! A CSV whose headings Golden doesn't recognise: show its first rows, let the person say which
//! column is the date, the description and the amount (or money out and money in), then import
//! it like any other statement. Duplicate checks, signs and filing work the same way.
use crate::{App, ImportReport};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnPick {
    pub date: Option<usize>,
    pub description: Option<usize>,
    /// One signed amount column…
    pub amount: Option<usize>,
    /// …or money out and money in in separate columns.
    pub debit: Option<usize>,
    pub credit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvPreview {
    pub headers: Vec<String>,
    /// Up to five rows.
    pub rows: Vec<Vec<String>>,
    /// Golden's best guess, to start from.
    pub guess: ColumnPick,
}

fn guess(headers: &[String]) -> ColumnPick {
    let lower: Vec<String> = headers.iter().map(|h| h.to_ascii_lowercase()).collect();
    let find = |words: &[&str], skip: &[Option<usize>]| {
        lower
            .iter()
            .position(|h| words.iter().any(|w| h.contains(w)))
            .filter(|i| !skip.contains(&Some(*i)))
    };
    let date = find(&["date", "when", "day", "posted"], &[]);
    let description = find(
        &[
            "desc",
            "payee",
            "name",
            "merchant",
            "detail",
            "narrative",
            "who",
            "memo",
        ],
        &[date],
    );
    let amount = find(
        &["amount", "amt", "value", "sum", "how much", "total"],
        &[date, description],
    );
    let debit = find(
        &["debit", "withdraw", "out", "paid", "charge"],
        &[date, description, amount],
    );
    let credit = find(
        &["credit", "deposit", "received", " in"],
        &[date, description, amount, debit],
    );
    ColumnPick {
        date,
        description,
        amount,
        debit: if amount.is_some() { None } else { debit },
        credit: if amount.is_some() { None } else { credit },
    }
}

impl App {
    /// The first rows of a CSV with a guess at its columns; None if it isn't a table.
    pub fn csv_preview(&self, bytes: &[u8]) -> Result<CsvPreview, String> {
        let text = String::from_utf8_lossy(bytes);
        let (headers, rows) = fin_ingest::csv_reader::table(&text, 5)
            .ok_or("This doesn't look like a CSV table with a header row.")?;
        Ok(CsvPreview {
            guess: guess(&headers),
            headers,
            rows,
        })
    }

    /// Import a CSV using the columns the person picked.
    pub fn import_file_mapped(
        &mut self,
        original_name: &str,
        bytes: &[u8],
        account: &str,
        kind: &str,
        pick: &ColumnPick,
    ) -> Result<ImportReport, String> {
        let text = String::from_utf8_lossy(bytes);
        let (headers, _) = fin_ingest::csv_reader::table(&text, 0)
            .ok_or("This doesn't look like a CSV table with a header row.")?;
        let n = headers.len();
        let ok = |c: Option<usize>| c.is_none_or(|i| i < n);
        if ![
            pick.date,
            pick.description,
            pick.amount,
            pick.debit,
            pick.credit,
        ]
        .into_iter()
        .all(ok)
        {
            return Err("Pick columns from this file.".into());
        }
        let date = pick.date.ok_or("Pick the column with the date.")?;
        if pick.amount.is_none() && pick.debit.is_none() && pick.credit.is_none() {
            return Err("Pick the amount column, or the money out and money in columns.".into());
        }
        let picked = [
            (Some(date), "Date"),
            (pick.description, "Description"),
            (pick.amount, "Amount"),
            (pick.debit, "Debit"),
            (pick.credit, "Credit"),
        ];
        let mut seen = std::collections::BTreeSet::new();
        for (c, _) in picked.iter() {
            if let Some(i) = c {
                if !seen.insert(*i) {
                    return Err("Each column can only be used once.".into());
                }
            }
        }
        let names: Vec<String> = (0..n)
            .map(|i| {
                picked
                    .iter()
                    .find(|(c, _)| *c == Some(i))
                    .map(|(_, name)| name.to_string())
                    .unwrap_or_else(|| format!("col{}", i + 1))
            })
            .collect();
        let fixed = fin_ingest::csv_reader::with_header(&text, &names);
        self.import_file(original_name, fixed.as_bytes(), account, kind)
    }
}
