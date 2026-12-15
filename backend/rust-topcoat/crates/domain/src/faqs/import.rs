//! FAQs from a CSV file: checked row by row and shown as a preview, then
//! imported all at once, or not at all.
//!
//! The header names the columns, in any order:
//!
//! ```text
//! question[en],answer[en],question[bn],answer[bn],active
//! ```
//!
//! - `question` and `answer` without a language mean the default language.
//! - Languages other than the default may be left out or empty.
//! - `active` is optional: `yes`/`no` (also `true`/`false`, `1`/`0`);
//!   empty means yes.
//! - The export writes exactly this format, so a list can be edited in a
//!   spreadsheet and imported again with "Replace".

use std::{collections::HashMap, str::FromStr};

use app_core::{
    error::AppError,
    locale::{Locales, Localized},
};

use super::model::{Faq, FaqInput, MAX_FAQS};
use crate::shared::{CsvRecord, parse_csv};

/// Larger files are refused before they are read.
pub const MAX_IMPORT_BYTES: usize = 1_000_000;

/// Add the rows after the current FAQs, or replace every FAQ with them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImportMode {
    #[default]
    Add,
    Replace,
}

impl ImportMode {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Replace => "replace",
        }
    }
}

impl FromStr for ImportMode {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "add" | "" => Ok(Self::Add),
            "replace" => Ok(Self::Replace),
            _ => Err(AppError::field("mode", "Choose add or replace.")),
        }
    }
}

/// One data row, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    /// Where the row starts in the file (the header is line 1).
    pub line: usize,
    pub input: FaqInput,
    /// Empty when the row can be imported.
    pub problems: Vec<String>,
}

/// What an import would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    pub mode: ImportMode,
    pub rows: Vec<ImportRow>,
    /// Problems with the file as a whole (header, size, too many rows).
    pub problems: Vec<String>,
    /// FAQs there are now (removed by [`ImportMode::Replace`]).
    pub existing: usize,
}

impl ImportPreview {
    /// Rows with a problem.
    #[must_use]
    pub fn rows_with_problems(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| !row.problems.is_empty())
            .count()
    }

    /// `true` when importing would succeed.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.problems.is_empty() && !self.rows.is_empty() && self.rows_with_problems() == 0
    }

    fn refused(mode: ImportMode, existing: usize, problem: String) -> Self {
        Self {
            mode,
            rows: Vec::new(),
            problems: vec![problem],
            existing,
        }
    }
}

/// The header the export writes and the import expects, for `locales`.
#[must_use]
pub fn columns(locales: &Locales) -> Vec<String> {
    let mut columns: Vec<String> = locales
        .all()
        .iter()
        .flat_map(|locale| [format!("question[{locale}]"), format!("answer[{locale}]")])
        .collect();
    columns.push("active".into());
    columns
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Column {
    Question(String),
    Answer(String),
    Active,
}

/// Reads the header row into columns, or says what is wrong with it.
fn read_header(cells: &[String], locales: &Locales) -> Result<Vec<Column>, String> {
    let default = locales.default_locale().as_str();
    let expected = columns(locales).join(",");
    let mut seen: Vec<Column> = Vec::new();
    for cell in cells {
        let name = cell.trim().to_lowercase();
        let column = match name.as_str() {
            "question" => Column::Question(default.to_owned()),
            "answer" => Column::Answer(default.to_owned()),
            "active" => Column::Active,
            other => {
                let parsed = other
                    .strip_suffix(']')
                    .and_then(|rest| rest.split_once('['))
                    .and_then(|(field, code)| {
                        let locale = locales.find(code)?.as_str().to_owned();
                        match field {
                            "question" => Some(Column::Question(locale)),
                            "answer" => Some(Column::Answer(locale)),
                            _ => None,
                        }
                    });
                parsed.ok_or_else(|| {
                    format!(
                        "Unknown column `{}`. The header should be: {expected}",
                        cell.trim()
                    )
                })?
            }
        };
        if seen.contains(&column) {
            return Err(format!("The column `{}` appears twice.", cell.trim()));
        }
        seen.push(column);
    }
    for needed in [
        Column::Question(default.to_owned()),
        Column::Answer(default.to_owned()),
    ] {
        if !seen.contains(&needed) {
            let name = match needed {
                Column::Question(_) => format!("question[{default}]"),
                _ => format!("answer[{default}]"),
            };
            return Err(format!(
                "The column `{name}` is missing. The header should be: {expected}"
            ));
        }
    }
    Ok(seen)
}

fn read_active(raw: &str) -> Option<bool> {
    match raw.trim().to_lowercase().as_str() {
        "" | "yes" | "y" | "true" | "1" => Some(true),
        "no" | "n" | "false" | "0" => Some(false),
        _ => None,
    }
}

/// Reads one data row into a FAQ and checks it on its own (duplicates are
/// found by [`preview`], which sees every row).
fn check_row(record: &CsvRecord, columns: &[Column], locales: &Locales) -> ImportRow {
    let mut problems = Vec::new();
    if record.cells.len() > columns.len() {
        problems.push(format!(
            "{} cells, but the header has {} columns.",
            record.cells.len(),
            columns.len()
        ));
    }
    let mut input = FaqInput {
        question: Localized::new(),
        answer: Localized::new(),
        active: true,
    };
    for (column, cell) in columns.iter().zip(&record.cells) {
        match column {
            Column::Question(locale) => input.question.set(locale, cell),
            Column::Answer(locale) => input.answer.set(locale, cell),
            Column::Active => match read_active(cell) {
                Some(active) => input.active = active,
                None => problems.push(format!("active: `{}` is not yes or no.", cell.trim())),
            },
        }
    }
    let input = match input.clone().validate(locales) {
        Ok(valid) => valid,
        Err(AppError::Validation(fields)) => {
            for (field, messages) in fields {
                for message in messages {
                    problems.push(format!("{field}: {message}"));
                }
            }
            input
        }
        Err(other) => {
            problems.push(other.to_string());
            input
        }
    };
    ImportRow {
        line: record.line,
        input,
        problems,
    }
}

/// Checks `text` as an import in `mode`, next to the `existing` FAQs.
#[must_use]
pub fn preview(text: &str, mode: ImportMode, locales: &Locales, existing: &[Faq]) -> ImportPreview {
    let count = existing.len();
    if text.len() > MAX_IMPORT_BYTES {
        return ImportPreview::refused(
            mode,
            count,
            format!("The file is larger than {} KB.", MAX_IMPORT_BYTES / 1000),
        );
    }
    let records = match parse_csv(text) {
        Ok(records) => records,
        Err(problem) => return ImportPreview::refused(mode, count, problem),
    };
    let Some((header, data)) = records.split_first() else {
        return ImportPreview::refused(
            mode,
            count,
            format!(
                "The file is empty. Start with the header: {}",
                columns(locales).join(",")
            ),
        );
    };
    let columns = match read_header(&header.cells, locales) {
        Ok(columns) => columns,
        Err(problem) => return ImportPreview::refused(mode, count, problem),
    };

    let default = locales.default_locale();
    let mut first_line: HashMap<String, usize> = HashMap::new();
    if mode == ImportMode::Add {
        for faq in existing {
            first_line.insert(faq.question.get(default, locales).to_lowercase(), 0);
        }
    }
    let mut rows: Vec<ImportRow> = data
        .iter()
        .map(|record| check_row(record, &columns, locales))
        .collect();
    for row in &mut rows {
        let key = row.input.question.get(default, locales).to_lowercase();
        if key.is_empty() {
            continue;
        }
        match first_line.get(&key) {
            Some(0) => row
                .problems
                .push("This question is already in the list.".into()),
            Some(line) => row.problems.push(format!("Same question as line {line}.")),
            None => {
                first_line.insert(key, row.line);
            }
        }
    }

    let mut problems = Vec::new();
    if rows.is_empty() {
        problems.push("The file has a header but no FAQs.".to_owned());
    }
    let total = match mode {
        ImportMode::Add => count + rows.len(),
        ImportMode::Replace => rows.len(),
    };
    if total > MAX_FAQS as usize {
        problems.push(format!(
            "That makes {total} FAQs; at most {MAX_FAQS} are allowed."
        ));
    }
    ImportPreview {
        mode,
        rows,
        problems,
        existing: count,
    }
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use uuid::Uuid;

    use super::*;

    fn locales() -> Locales {
        Locales::parse("en,bn").unwrap()
    }

    fn existing(question: &str) -> Faq {
        let at = DateTime::from_timestamp(1_767_225_600, 0).unwrap();
        Faq {
            id: Uuid::now_v7(),
            question: Localized::new().with("en", question),
            answer: Localized::new().with("en", "Yes."),
            active: true,
            position: 1,
            revision: 1,
            created_at: at,
            updated_at: at,
            updated_by: None,
        }
    }

    #[test]
    fn the_header_matches_the_export() {
        assert_eq!(
            columns(&locales()).join(","),
            "question[en],answer[en],question[bn],answer[bn],active"
        );
    }

    #[test]
    fn good_rows_are_ready_with_every_language_and_the_active_flag() {
        let text = "question[en],answer[en],question[bn],answer[bn],active\n\
                    Is it free?,Yes.,এটা কি ফ্রি?,হ্যাঁ।,yes\n\
                    \"Which devices?\",\"- Android\n- iOS\",,,no\n";

        let result = preview(text, ImportMode::Add, &locales(), &[]);

        assert!(result.is_ready(), "{result:?}");
        assert_eq!(result.rows.len(), 2);
        assert_eq!(
            result.rows[0].input.question.exact("bn"),
            Some("এটা কি ফ্রি?")
        );
        assert!(!result.rows[1].input.active);
        assert_eq!(result.rows[1].line, 3);
    }

    #[test]
    fn short_column_names_mean_the_default_language_in_any_order() {
        let result = preview(
            "Answer,Question\nYes.,Is it free?",
            ImportMode::Add,
            &locales(),
            &[],
        );
        assert!(result.is_ready());
        assert_eq!(
            result.rows[0].input.question.exact("en"),
            Some("Is it free?")
        );
    }

    #[test]
    fn header_problems_refuse_the_whole_file() {
        let cases = [
            ("", "The file is empty"),
            (
                "question[en],answer[en],price\nA,B,1",
                "Unknown column `price`",
            ),
            (
                "question[fr],answer[en]\nA,B",
                "Unknown column `question[fr]`",
            ),
            ("question,question[en],answer\nA,B,C", "appears twice"),
            ("question[bn],answer[bn]\nA,B", "`question[en]` is missing"),
            ("question,answer\n", "no FAQs"),
            ("question,answer\n\"open", "never closed"),
        ];
        for (text, expected) in cases {
            let result = preview(text, ImportMode::Add, &locales(), &[]);
            assert!(!result.is_ready());
            assert!(
                result.problems.iter().any(|p| p.contains(expected)),
                "{text:?}: {:?}",
                result.problems
            );
        }
    }

    #[test]
    fn row_problems_name_the_field() {
        let text = "question,answer,active\n,Yes.,\nOK?,<b>no</b>,maybe\nA?,B,,extra";

        let result = preview(text, ImportMode::Add, &locales(), &[]);

        assert!(!result.is_ready());
        assert_eq!(result.rows_with_problems(), 3);
        assert!(result.rows[0].problems[0].starts_with("question[en]:"));
        assert!(
            result.rows[1]
                .problems
                .iter()
                .any(|p| p.starts_with("active:"))
        );
        assert!(
            result.rows[1]
                .problems
                .iter()
                .any(|p| p.starts_with("answer[en]:"))
        );
        assert!(result.rows[2].problems[0].contains("4 cells"));
    }

    #[test]
    fn duplicates_are_found_in_the_file_and_against_the_list_when_adding() {
        let text = "question,answer\nIs it free?,Yes.\nis it FREE?,Yes!\nNew one?,Yes.";
        let current = [existing("New one?")];

        let added = preview(text, ImportMode::Add, &locales(), &current);
        let replaced = preview(text, ImportMode::Replace, &locales(), &current);

        assert_eq!(added.rows[1].problems, ["Same question as line 2."]);
        assert_eq!(
            added.rows[2].problems,
            ["This question is already in the list."]
        );
        assert_eq!(
            replaced.rows_with_problems(),
            1,
            "replace ignores the old list"
        );
        assert_eq!(replaced.existing, 1);
    }

    #[test]
    fn the_limit_counts_existing_faqs_only_when_adding() {
        let text = format!(
            "question,answer\n{}",
            (1..=MAX_FAQS)
                .map(|n| format!("Q{n}?,A"))
                .collect::<Vec<_>>()
                .join("\n")
        );
        let current = [existing("Old?")];

        let added = preview(&text, ImportMode::Add, &locales(), &current);
        let replaced = preview(&text, ImportMode::Replace, &locales(), &current);

        assert!(added.problems.iter().any(|p| p.contains("201 FAQs")));
        assert!(replaced.is_ready());
    }

    #[test]
    fn modes_parse() {
        assert_eq!("".parse::<ImportMode>().unwrap(), ImportMode::Add);
        assert_eq!(
            "replace".parse::<ImportMode>().unwrap(),
            ImportMode::Replace
        );
        assert!("merge".parse::<ImportMode>().is_err());
    }
}
