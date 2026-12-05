//! Your data is yours: exports work in every licence state, including after the trial ends.
use crate::App;
use fin_db::sides::Side;
use std::path::{Path, PathBuf};

/// RFC 4180 quoting, plus a guard so a payee like "=cmd()" cannot run as a spreadsheet formula.
fn cell(text: &str) -> String {
    let risky = text.starts_with(['=', '+', '@', '-', '\t', '\r']) && text.parse::<f64>().is_err();
    let guarded = if risky {
        format!("'{text}")
    } else {
        text.to_string()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

fn dollars(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let a = cents.abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// One exported row: date, account, payee, memo, amount in cents, category, side.
struct Row {
    day: String,
    account: String,
    payee: String,
    memo: String,
    cents: i64,
    category: String,
    side: String,
}

fn side_label(s: Side) -> &'static str {
    match s {
        Side::Personal => "Personal",
        Side::Business => "Business",
    }
}

impl App {
    /// The rows of an export, oldest first. With the business switch on each row gets a side;
    /// with `side` given only that side's money is kept, and a split line becomes one row per
    /// part on that side, so a business-only export adds up to business cash flow.
    fn export_rows(
        &self,
        from: &str,
        to: &str,
        side: Option<&str>,
    ) -> Result<(Vec<Row>, bool), String> {
        let from_d = crate::parse_day(from)?;
        let to_d = crate::parse_day(to)?;
        let business = self.business_enabled();
        let only = if business {
            crate::business::side_filter(side)?
        } else {
            None
        };
        let names: std::collections::HashMap<i64, String> = self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, n, _, _)| (id.0, n))
            .collect();
        let accounts = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand = self.db.txn_sides().map_err(|e| e.to_string())?;
        let splits = if business {
            self.db.all_sided_splits().map_err(|e| e.to_string())?
        } else {
            Default::default()
        };
        let mut txns = self
            .db
            .txns_between(from_d, to_d)
            .map_err(|e| e.to_string())?;
        txns.sort_by(|a, b| a.day.cmp(&b.day).then(a.id.cmp(&b.id)));
        let mut out = vec![];
        for t in txns {
            let line_side = hand
                .get(&t.id)
                .or_else(|| accounts.get(&t.account.0))
                .copied()
                .unwrap_or(Side::Personal);
            let base = |cents: i64, category: Option<&str>, s: Side| Row {
                day: t.day.format("%Y-%m-%d").to_string(),
                account: names.get(&t.account.0).cloned().unwrap_or_default(),
                payee: t.payee.clone(),
                memo: t.memo.clone(),
                cents,
                category: category.unwrap_or("").to_string(),
                side: if business {
                    side_label(s).to_string()
                } else {
                    String::new()
                },
            };
            match (only, splits.get(&t.id)) {
                (Some(want), Some(parts)) => {
                    for (c, n, s) in parts {
                        let s = s.unwrap_or(line_side);
                        if s == want {
                            out.push(base(*n, Some(c), s));
                        }
                    }
                }
                (Some(want), None) if line_side != want => {}
                // In the whole-household file, a split with parts on different sides is
                // written as its parts, so the Side column adds up to each side's totals.
                (None, Some(parts))
                    if parts.iter().any(|p| p.2.is_some_and(|s| s != line_side)) =>
                {
                    for (c, n, s) in parts {
                        out.push(base(*n, Some(c), s.unwrap_or(line_side)));
                    }
                }
                _ => out.push(base(t.amount.cents(), t.category.as_deref(), line_side)),
            }
        }
        Ok((out, business))
    }

    /// Every transaction between two dates (oldest first) as CSV text.
    pub fn transactions_csv(&self, from: &str, to: &str) -> Result<String, String> {
        self.side_transactions_csv(from, to, None)
    }

    /// As `transactions_csv`, for one side ("personal" or "business") or all.
    pub fn side_transactions_csv(
        &self,
        from: &str,
        to: &str,
        side: Option<&str>,
    ) -> Result<String, String> {
        let (rows, business) = self.export_rows(from, to, side)?;
        let mut out = String::from("Date,Account,Payee,Memo,Amount,Category");
        out.push_str(if business { ",Side\r\n" } else { "\r\n" });
        for r in rows {
            out.push_str(&format!(
                "{},{},{},{},{},{}",
                r.day,
                cell(&r.account),
                cell(&r.payee),
                cell(&r.memo),
                dollars(r.cents),
                cell(&r.category),
            ));
            if business {
                out.push(',');
                out.push_str(&r.side);
            }
            out.push_str("\r\n");
        }
        Ok(out)
    }

    /// Every transaction between two dates (oldest first) as an Excel workbook, with amounts as
    /// numbers so they add up in the spreadsheet.
    pub fn transactions_xlsx(&self, from: &str, to: &str) -> Result<Vec<u8>, String> {
        self.side_transactions_xlsx(from, to, None)
    }

    /// As `transactions_xlsx`, for one side or all.
    pub fn side_transactions_xlsx(
        &self,
        from: &str,
        to: &str,
        side: Option<&str>,
    ) -> Result<Vec<u8>, String> {
        use crate::xlsx::{workbook, Cell, Sheet};
        let (rows, business) = self.export_rows(from, to, side)?;
        let text = |s: &str| Cell::Text(s.to_string());
        let mut head = vec!["Date", "Account", "Payee", "Memo", "Amount", "Category"];
        if business {
            head.push("Side");
        }
        let mut out = vec![head.iter().map(|h| text(h)).collect::<Vec<_>>()];
        for r in rows {
            let mut row = vec![
                match chrono::NaiveDate::parse_from_str(&r.day, "%Y-%m-%d") {
                    Ok(d) => Cell::Date(d),
                    Err(_) => Cell::Text(r.day),
                },
                text(&r.account),
                text(&r.payee),
                text(&r.memo),
                Cell::Money(r.cents),
                text(&r.category),
            ];
            if business {
                row.push(text(&r.side));
            }
            out.push(row);
        }
        Ok(workbook(&[Sheet::new("Transactions", out).with_filter()]))
    }

    /// Write the CSV into `dir` and return the file's path.
    pub fn export_transactions(&self, dir: &Path, from: &str, to: &str) -> Result<PathBuf, String> {
        self.export_side_transactions(dir, from, to, None)
    }

    /// As `export_transactions`, for one side; the file name says which.
    pub fn export_side_transactions(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        side: Option<&str>,
    ) -> Result<PathBuf, String> {
        let csv = self.side_transactions_csv(from, to, side)?;
        write_new(
            dir,
            &file_base(from, to, self.export_side(side)?),
            "csv",
            csv.as_bytes(),
        )
    }

    /// Write the Excel workbook into `dir` and return the file's path.
    pub fn export_transactions_xlsx(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
    ) -> Result<PathBuf, String> {
        self.export_side_transactions_xlsx(dir, from, to, None)
    }

    pub fn export_side_transactions_xlsx(
        &self,
        dir: &Path,
        from: &str,
        to: &str,
        side: Option<&str>,
    ) -> Result<PathBuf, String> {
        let book = self.side_transactions_xlsx(from, to, side)?;
        write_new(
            dir,
            &file_base(from, to, self.export_side(side)?),
            "xlsx",
            &book,
        )
    }

    fn export_side(&self, side: Option<&str>) -> Result<Option<Side>, String> {
        let s = crate::business::side_filter(side)?;
        Ok(if self.business_enabled() { s } else { None })
    }
}

fn file_base(from: &str, to: &str, side: Option<Side>) -> String {
    match side {
        Some(s) => format!("golden-{}-transactions-{from}-to-{to}", s.as_str()),
        None => format!("golden-transactions-{from}-to-{to}"),
    }
}

/// Write `data` to `dir/base.ext`, adding " (2)", " (3)" and so on rather than overwrite.
fn write_new(dir: &Path, base: &str, ext: &str, data: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut path = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    Ok(path)
}
