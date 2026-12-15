//! CSV files for admin exports (RFC 4180, UTF-8 with a BOM so Excel reads
//! Bangla and other non-Latin text correctly).

/// Starts a CSV document with its header row.
#[must_use]
pub fn csv_document(headers: &[&str]) -> String {
    let mut out = String::from('\u{feff}');
    push_row(&mut out, headers.iter().copied());
    out
}

/// Appends one row. Every cell is quoted when needed and guarded against
/// formula injection.
pub fn push_row<'a>(out: &mut String, cells: impl IntoIterator<Item = &'a str>) {
    let mut first = true;
    for cell in cells {
        if !first {
            out.push(',');
        }
        first = false;
        push_cell(out, cell);
    }
    out.push_str("\r\n");
}

fn push_cell(out: &mut String, cell: &str) {
    // A cell starting with = + - @ (or a tab or carriage return) would run
    // as a formula in a spreadsheet: user-entered names must stay text.
    let guarded = if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_owned()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        out.push('"');
        out.push_str(&guarded.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(&guarded);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_escapes_and_guards_cells() {
        let mut csv = csv_document(&["name", "note"]);
        push_row(&mut csv, ["Ada, Countess", "says \"hi\""]);
        push_row(&mut csv, ["=HYPERLINK(\"x\")", "-5"]);
        push_row(&mut csv, ["line\nbreak", "আদা"]);

        assert_eq!(
            csv,
            "\u{feff}name,note\r\n\
             \"Ada, Countess\",\"says \"\"hi\"\"\"\r\n\
             \"'=HYPERLINK(\"\"x\"\")\",'-5\r\n\
             \"line\nbreak\",আদা\r\n"
        );
    }
}
