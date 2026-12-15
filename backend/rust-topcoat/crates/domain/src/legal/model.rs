use std::{fmt, str::FromStr};

use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::{app_status::Platform, shared::check_markdown};

pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_BODY_CHARS: usize = 100_000;
/// "What changed", shown to users who must accept again.
pub const MAX_SUMMARY_CHARS: usize = 300;
/// A version may be scheduled at most this far ahead.
pub const MAX_EFFECTIVE_DAYS: i64 = 365;
/// The publish form warns when users who must accept get less notice.
pub const SHORT_NOTICE_DAYS: i64 = 7;

/// The legal documents. Add one the same way (for example an account
/// deletion policy): its slug, label, template and the SQL `CHECK`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LegalDocType {
    Privacy,
    Terms,
}

impl LegalDocType {
    pub const ALL: [Self; 2] = [Self::Privacy, Self::Terms];

    /// Stored value, API `type` and website path (`/privacy`).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Privacy => "privacy",
            Self::Terms => "terms",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Privacy => "Privacy policy",
            Self::Terms => "Terms of service",
        }
    }

    /// The English starting text, with `{{PLACEHOLDERS}}` and `[REVIEW: …]`
    /// notes that must be replaced before publishing.
    #[must_use]
    pub fn template(self) -> &'static str {
        match self {
            Self::Privacy => include_str!("templates/privacy.en.md"),
            Self::Terms => include_str!("templates/terms.en.md"),
        }
    }
}

impl FromStr for LegalDocType {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|doc| doc.as_str() == value)
            .ok_or(AppError::NotFound)
    }
}

impl fmt::Display for LegalDocType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where the user accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AcceptanceSource {
    /// The sign-up checkbox.
    Signup,
    /// The "we updated our terms" screen.
    Reaccept,
}

impl AcceptanceSource {
    pub const ALL: [Self; 2] = [Self::Signup, Self::Reaccept];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Signup => "signup",
            Self::Reaccept => "reaccept",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Signup => "At sign-up",
            Self::Reaccept => "When asked again",
        }
    }
}

impl FromStr for AcceptanceSource {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|source| source.as_str() == value)
            .ok_or_else(|| AppError::field("source", "Send signup or reaccept."))
    }
}

/// One version of a document. Drafts can change; published versions never do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalVersion {
    pub id: Uuid,
    pub doc_type: LegalDocType,
    /// 1, 2, 3 … per document.
    pub version: u32,
    pub title: Localized,
    /// Markdown in the allowed subset.
    pub body: Localized,
    /// What changed since the last version; empty for version 1.
    pub change_summary: Localized,
    /// Signed-in users must accept this version before going on.
    pub requires_acceptance: bool,
    /// `None` while a draft.
    pub effective_at: Option<DateTime<Utc>>,
    pub published_at: Option<DateTime<Utc>>,
    pub published_by: Option<Uuid>,
    /// Goes up on every save of a draft.
    pub revision: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LegalVersion {
    #[must_use]
    pub fn is_published(&self) -> bool {
        self.published_at.is_some()
    }

    /// Published and already in effect at `now`.
    #[must_use]
    pub fn is_in_effect(&self, now: DateTime<Utc>) -> bool {
        self.is_published() && self.effective_at.is_some_and(|at| at <= now)
    }
}

/// One document at one moment: what is in effect, what comes next, the
/// draft and every published version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalDocument {
    pub doc_type: LegalDocType,
    /// The newest version in effect.
    pub current: Option<LegalVersion>,
    /// A published version that takes effect later (at most one).
    pub upcoming: Option<LegalVersion>,
    pub draft: Option<LegalVersion>,
    /// Published versions, newest first (the upcoming one included).
    pub published: Vec<LegalVersion>,
    /// The version every user must have accepted: the newest one in effect
    /// that required acceptance.
    pub required_version: Option<u32>,
}

impl LegalDocument {
    #[must_use]
    pub fn build(
        doc_type: LegalDocType,
        mut versions: Vec<LegalVersion>,
        now: DateTime<Utc>,
    ) -> Self {
        versions.sort_by_key(|version| std::cmp::Reverse(version.version));
        let draft = versions.iter().find(|v| !v.is_published()).cloned();
        let published: Vec<LegalVersion> = versions
            .into_iter()
            .filter(LegalVersion::is_published)
            .collect();
        let current = published.iter().find(|v| v.is_in_effect(now)).cloned();
        let upcoming = published.iter().find(|v| !v.is_in_effect(now)).cloned();
        let required_version = published
            .iter()
            .filter(|v| v.is_in_effect(now) && v.requires_acceptance)
            .map(|v| v.version)
            .max();
        Self {
            doc_type,
            current,
            upcoming,
            draft,
            published,
            required_version,
        }
    }

    /// A published version by number.
    #[must_use]
    pub fn version(&self, number: u32) -> Option<&LegalVersion> {
        self.published.iter().find(|v| v.version == number)
    }
}

/// Whether a user who accepted up to `accepted` must accept again.
#[must_use]
pub fn must_accept(required: Option<u32>, accepted: Option<u32>) -> bool {
    match (required, accepted) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(required), Some(accepted)) => accepted < required,
    }
}

/// The text an admin writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftInput {
    pub title: Localized,
    pub body: Localized,
    pub change_summary: Localized,
}

/// When and how a draft goes live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublishInput {
    /// `None`: at once.
    pub effective_at: Option<DateTime<Utc>>,
    pub requires_acceptance: bool,
}

/// `{{PLACEHOLDERS}}`, `[REVIEW…]` and `[TODO…]` notes left in `text`.
#[must_use]
pub fn placeholders(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start..];
        // Up to the closing braces, or 40 characters when they are missing.
        let end = after.find("}}").map_or_else(
            || {
                after
                    .char_indices()
                    .nth(40)
                    .map_or(after.len(), |(index, _)| index)
            },
            |end| end + 2,
        );
        let token = after[..end].to_owned();
        if !found.contains(&token) {
            found.push(token);
        }
        rest = &after[end..];
    }
    if text.contains("}}") && found.is_empty() {
        found.push("}}".to_owned());
    }
    for marker in ["[REVIEW", "[TODO"] {
        if text.contains(marker) {
            found.push(format!("{marker}: …]"));
        }
    }
    found
}

impl DraftInput {
    /// Checks the text. With `for_publish`, placeholders and notes are refused
    /// too. Errors are keyed like the form: `title[en]`, `body[bn]`.
    pub fn validate(self, locales: &Locales, for_publish: bool) -> AppResult<Self> {
        let mut errors = FieldErrors::new();
        let title = localized(
            &mut errors,
            "title",
            self.title,
            locales,
            true,
            MAX_TITLE_CHARS,
        );
        let body = localized(
            &mut errors,
            "body",
            self.body,
            locales,
            true,
            MAX_BODY_CHARS,
        );
        let change_summary = localized(
            &mut errors,
            "change_summary",
            self.change_summary,
            locales,
            false,
            MAX_SUMMARY_CHARS,
        );
        for (locale, text) in body.iter() {
            if let Err(problem) = check_markdown(text) {
                errors
                    .entry(format!("body[{locale}]"))
                    .or_default()
                    .push(problem);
            }
        }
        if for_publish {
            for (name, value) in [
                ("title", &title),
                ("body", &body),
                ("change_summary", &change_summary),
            ] {
                for (locale, text) in value.iter() {
                    let left = placeholders(text);
                    if !left.is_empty() {
                        errors
                            .entry(format!("{name}[{locale}]"))
                            .or_default()
                            .push(format!(
                                "Replace these before publishing: {}",
                                left.join(", ")
                            ));
                    }
                }
            }
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        Ok(Self {
            title,
            body,
            change_summary,
        })
    }
}

fn localized(
    errors: &mut FieldErrors,
    name: &str,
    value: Localized,
    locales: &Locales,
    required: bool,
    max_chars: usize,
) -> Localized {
    value
        .validate(locales, required, max_chars)
        .unwrap_or_else(|problems| {
            for problem in problems {
                let field = problem
                    .locale
                    .map_or_else(|| name.to_owned(), |locale| format!("{name}[{locale}]"));
                errors.entry(field).or_default().push(problem.message);
            }
            Localized::new()
        })
}

/// Proof that a user accepted one exact text. Append-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalAcceptance {
    pub id: Uuid,
    pub user_id: Uuid,
    pub version_id: Uuid,
    pub doc_type: LegalDocType,
    pub version: u32,
    /// The language of the text the user saw.
    pub locale: String,
    /// SHA-256 (hex) of that text, so the exact words can be proven later.
    pub body_sha256: String,
    pub source: AcceptanceSource,
    pub platform: Platform,
    pub app_build: Option<u32>,
    pub accepted_at: DateTime<Utc>,
}

/// One document for one user: `GET /api/v1/legal/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentItem {
    pub doc_type: LegalDocType,
    pub current: LegalVersion,
    pub accepted_version: Option<u32>,
    pub must_accept: bool,
}

/// How many users accepted a version, per source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptanceCount {
    pub version_id: Uuid,
    pub source: AcceptanceSource,
    pub count: u64,
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn version(number: u32, effective_in_days: Option<i64>, requires: bool) -> LegalVersion {
        let now = DateTime::from_timestamp(1_767_225_600, 0).unwrap();
        LegalVersion {
            id: Uuid::now_v7(),
            doc_type: LegalDocType::Terms,
            version: number,
            title: Localized::new().with("en", "Terms"),
            body: Localized::new().with("en", "Text"),
            change_summary: Localized::new(),
            requires_acceptance: requires,
            effective_at: effective_in_days.map(|days| now + Duration::days(days)),
            published_at: effective_in_days.map(|_| now),
            published_by: None,
            revision: 1,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn current_upcoming_draft_and_the_required_version() {
        let now = DateTime::from_timestamp(1_767_225_600, 0).unwrap();
        let doc = LegalDocument::build(
            LegalDocType::Terms,
            vec![
                version(1, Some(-30), true),
                version(2, Some(-1), false), // a typo fix
                version(3, Some(30), true),  // announced, not yet in effect
                version(4, None, true),      // draft
            ],
            now,
        );

        assert_eq!(doc.current.unwrap().version, 2);
        assert_eq!(doc.upcoming.unwrap().version, 3);
        assert_eq!(doc.draft.unwrap().version, 4);
        assert_eq!(
            doc.published.iter().map(|v| v.version).collect::<Vec<_>>(),
            [3, 2, 1]
        );
        // Version 2 needed no new consent, and 3 is not in effect yet.
        assert_eq!(doc.required_version, Some(1));
    }

    #[test]
    fn who_must_accept() {
        assert!(!must_accept(None, None));
        assert!(must_accept(Some(1), None));
        assert!(must_accept(Some(3), Some(2)));
        assert!(!must_accept(Some(3), Some(3)));
        assert!(!must_accept(Some(1), Some(2)));
    }

    #[test]
    fn placeholders_and_notes_are_found() {
        assert_eq!(
            placeholders("Hi {{APP_NAME}}, write to {{CONTACT_EMAIL}}. [REVIEW: check]"),
            ["{{APP_NAME}}", "{{CONTACT_EMAIL}}", "[REVIEW: …]"]
        );
        assert_eq!(placeholders("broken }} brace"), ["}}"]);
        assert_eq!(placeholders("[TODO add more]"), ["[TODO: …]"]);
        assert_eq!(placeholders("All filled in."), Vec::<String>::new());
    }

    #[test]
    fn templates_are_valid_drafts_but_cannot_be_published() {
        for doc in LegalDocType::ALL {
            let input = DraftInput {
                title: Localized::new().with("en", doc.label()),
                body: Localized::new().with("en", doc.template()),
                change_summary: Localized::new(),
            };

            assert!(
                input.clone().validate(&Locales::default(), false).is_ok(),
                "{doc}"
            );
            let Err(AppError::Validation(fields)) = input.validate(&Locales::default(), true)
            else {
                panic!("{doc} published with placeholders");
            };
            assert!(
                fields["body[en]"][0].starts_with("Replace these before publishing: ")
                    && fields["body[en]"][0].contains("{{APP_NAME}}")
                    && fields["body[en]"][0].contains("[REVIEW: …]")
            );
        }
    }
}
