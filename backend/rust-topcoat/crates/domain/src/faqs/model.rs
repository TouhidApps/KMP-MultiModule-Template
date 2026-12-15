use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::{check_localized, check_markdown};

/// FAQs per deployment: one page lists them all, without paging.
pub const MAX_FAQS: u32 = 200;
pub const MAX_QUESTION_CHARS: usize = 200;
pub const MAX_ANSWER_CHARS: usize = 5_000;

/// One question and its answer, in every language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Faq {
    pub id: Uuid,
    pub question: Localized,
    /// Markdown in the allowed subset.
    pub answer: Localized,
    /// Hidden FAQs stay in the admin list only.
    pub active: bool,
    /// Lower comes first. Not unique; ties go by creation time.
    pub position: u32,
    /// Goes up by one on every save; a save from an older revision is refused.
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

impl Faq {
    /// The languages the answer is written in.
    #[must_use]
    pub fn languages(&self) -> Vec<String> {
        self.answer
            .iter()
            .map(|(locale, _)| locale.to_owned())
            .collect()
    }
}

/// What an admin submits, or one row of an import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaqInput {
    pub question: Localized,
    pub answer: Localized,
    pub active: bool,
}

impl FaqInput {
    /// Trims, keeps offered languages only, and checks every field. Errors
    /// are keyed like the form: `question[en]`, `answer[bn]`.
    pub fn validate(self, locales: &Locales) -> AppResult<Self> {
        let mut errors = FieldErrors::new();
        let question = check_localized(
            &mut errors,
            "question",
            self.question,
            locales,
            true,
            MAX_QUESTION_CHARS,
        );
        let answer = check_localized(
            &mut errors,
            "answer",
            self.answer,
            locales,
            true,
            MAX_ANSWER_CHARS,
        );
        for (locale, text) in answer.iter() {
            if let Err(problem) = check_markdown(text) {
                errors
                    .entry(format!("answer[{locale}]"))
                    .or_default()
                    .push(problem);
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(Self {
            question,
            answer,
            active: self.active,
        })
    }
}

/// Which way an admin moves a FAQ in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
}

impl Move {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }
}

impl std::str::FromStr for Move {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "up" => Ok(Self::Up),
            "down" => Ok(Self::Down),
            _ => Err(AppError::NotFound),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locales() -> Locales {
        Locales::parse("en,bn").unwrap()
    }

    #[test]
    fn the_default_language_is_required_and_text_is_trimmed() {
        let ok = FaqInput {
            question: Localized::new()
                .with("en", "  Is it free? ")
                .with("bn", "এটা কি ফ্রি?"),
            answer: Localized::new().with("en", "Yes."),
            active: true,
        }
        .validate(&locales())
        .unwrap();
        let missing = FaqInput {
            question: Localized::new().with("bn", "এটা কি ফ্রি?"),
            answer: Localized::new(),
            active: true,
        }
        .validate(&locales());

        assert_eq!(ok.question.exact("en"), Some("Is it free?"));
        let AppError::Validation(fields) = missing.unwrap_err() else {
            panic!("expected field errors");
        };
        assert!(fields.contains_key("question[en]"));
        assert!(fields.contains_key("answer[en]"));
    }

    #[test]
    fn answers_use_the_markdown_subset_and_have_a_length_limit() {
        let input = |answer: &str| FaqInput {
            question: Localized::new().with("en", "Q?"),
            answer: Localized::new().with("en", answer),
            active: true,
        };

        let html = input("<b>Yes</b>").validate(&locales());
        let long = input(&"a".repeat(MAX_ANSWER_CHARS + 1)).validate(&locales());
        let list = input("- Android\n- iOS\n\n[More](https://example.com)").validate(&locales());

        assert!(matches!(html, Err(AppError::Validation(f)) if f.contains_key("answer[en]")));
        assert!(matches!(long, Err(AppError::Validation(f)) if f.contains_key("answer[en]")));
        assert!(list.is_ok());
    }

    #[test]
    fn moves_parse_from_the_url() {
        assert_eq!("up".parse::<Move>().unwrap(), Move::Up);
        assert_eq!(Move::Down.as_str().parse::<Move>().unwrap(), Move::Down);
        assert!("sideways".parse::<Move>().is_err());
    }
}
