//! Reading CSV text that admins paste or upload (RFC 4180, as Excel,
//! Numbers and Google Sheets save it), and cells copied straight from a
//! spreadsheet, which arrive separated by tabs. The writer is
//! `web/src/http/csv.rs`.

/// One record and the line it starts on (1-based, for error messages).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvRecord {
    pub line: usize,
    pub cells: Vec<String>,
}

/// Splits `text` into records, separated by commas, or by tabs when the
/// first line has a tab (cells pasted from a spreadsheet).
///
/// - A UTF-8 byte order mark is skipped.
/// - Fields may be quoted; `""` inside quotes is one `"`, and quoted fields
///   may hold commas and line breaks.
/// - Lines end with `\n` or `\r\n`; blank lines are skipped.
/// - A cell our exports guarded against spreadsheet formulas (`'=1+1`) is
///   read back without the guard.
///
/// # Errors
/// A quote left open, or text right after a closing quote, with its line.
pub fn parse_csv(text: &str) -> Result<Vec<CsvRecord>, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first_line = text.lines().next().unwrap_or_default();
    let separator = if first_line.contains('\t') { '\t' } else { ',' };
    let mut records = Vec::new();
    let mut cells: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut line = 1;
    let mut record_line = 1;
    let mut in_quotes = false;
    let mut after_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => {
                    in_quotes = false;
                    after_quotes = true;
                }
                '\n' => {
                    line += 1;
                    cell.push('\n');
                }
                '\r' if chars.peek() == Some(&'\n') => {}
                other => cell.push(other),
            }
            continue;
        }
        match c {
            c if c == separator => {
                cells.push(unguard(std::mem::take(&mut cell)));
                after_quotes = false;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                cells.push(unguard(std::mem::take(&mut cell)));
                push_record(&mut records, record_line, std::mem::take(&mut cells));
                after_quotes = false;
                line += 1;
                record_line = line;
            }
            '"' if cell.is_empty() && !after_quotes => in_quotes = true,
            other if after_quotes => {
                return Err(format!(
                    "Line {line}: `{other}` after a closing quote. Put the whole cell in quotes."
                ));
            }
            other => cell.push(other),
        }
    }
    if in_quotes {
        return Err(format!(
            "Line {record_line}: a quote is never closed. Check the cell that starts there."
        ));
    }
    if !cell.is_empty() || !cells.is_empty() || after_quotes {
        cells.push(unguard(cell));
        push_record(&mut records, record_line, cells);
    }
    Ok(records)
}

fn push_record(records: &mut Vec<CsvRecord>, line: usize, cells: Vec<String>) {
    if cells.iter().any(|cell| !cell.trim().is_empty()) {
        records.push(CsvRecord { line, cells });
    }
}

/// `'=SUM(A1)` → `=SUM(A1)`: undoes the export's formula guard.
fn unguard(cell: String) -> String {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(['=', '+', '-', '@']) => rest.to_owned(),
        _ => cell,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(text: &str) -> Vec<Vec<String>> {
        parse_csv(text)
            .unwrap()
            .into_iter()
            .map(|record| record.cells)
            .collect()
    }

    #[test]
    fn reads_plain_and_quoted_cells() {
        let text = "\u{feff}a,b\r\n\"x, y\",\"say \"\"hi\"\"\"\r\n";
        assert_eq!(cells(text), [vec!["a", "b"], vec!["x, y", "say \"hi\""]]);
    }

    #[test]
    fn quoted_cells_keep_line_breaks_and_lines_are_counted() {
        let records = parse_csv("q,a\n\"two\nlines\",x\n\nlast,y").unwrap();
        assert_eq!(records[1].cells, ["two\nlines", "x"]);
        assert_eq!(records[1].line, 2);
        assert_eq!(records[2].line, 5, "blank line skipped, numbering kept");
        assert_eq!(records.len(), 3);
    }

    #[test]
    fn empty_cells_and_a_missing_last_newline() {
        assert_eq!(cells("a,,c"), [vec!["a", "", "c"]]);
        assert!(cells("\"\"").is_empty(), "a row of empty cells is skipped");
        assert_eq!(cells("a,\"\""), [vec!["a", ""]]);
    }

    #[test]
    fn cells_pasted_from_a_spreadsheet_are_split_on_tabs() {
        assert_eq!(
            cells("question\tanswer\r\nIs it free, really?\t\"Yes.\nAlways.\"\r\n"),
            [
                vec!["question", "answer"],
                vec!["Is it free, really?", "Yes.\nAlways."]
            ]
        );
    }

    #[test]
    fn bangla_text_survives() {
        assert_eq!(cells("প্রশ্ন,উত্তর"), [vec!["প্রশ্ন", "উত্তর"]]);
    }

    #[test]
    fn formula_guard_is_removed() {
        assert_eq!(cells("'=1+1,'hello"), [vec!["=1+1", "'hello"]]);
    }

    #[test]
    fn broken_quotes_are_reported_with_the_line() {
        assert!(
            parse_csv("a\n\"open,b\nc")
                .unwrap_err()
                .starts_with("Line 2:")
        );
        assert!(parse_csv("\"a\"b,c").unwrap_err().starts_with("Line 1:"));
    }
}
