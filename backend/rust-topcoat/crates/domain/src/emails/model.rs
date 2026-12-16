use app_core::{
    error::{AppError, AppResult, FieldErrors},
    locale::{Locales, Localized},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::text::{Piece, pieces, shows};
use crate::shared::check_localized;

pub const MAX_SUBJECT_CHARS: usize = 150;
pub const MAX_BODY_CHARS: usize = 5000;

/// Who gets an email.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailAudience {
    AppUsers,
    Admins,
}

impl EmailAudience {
    pub const ALL: [Self; 2] = [Self::AppUsers, Self::Admins];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::AppUsers => "To app users",
            Self::Admins => "To admins",
        }
    }
}

/// A value an email can show, written `{{name}}` in its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmailValue {
    pub name: &'static str,
    pub description: &'static str,
    /// Shown in previews and test emails.
    pub sample: &'static str,
    /// The text must show it: the email is useless without it.
    pub required: bool,
}

/// Values every email can show. Their samples are the real ones.
pub const SITE_VALUES: [EmailValue; 2] = [
    EmailValue {
        name: "app_name",
        description: "The app's name",
        sample: "",
        required: false,
    },
    EmailValue {
        name: "site_url",
        description: "The website's address, without a / at the end",
        sample: "",
        required: false,
    },
];

/// A subject and text in one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmailText {
    pub locale: &'static str,
    pub subject: &'static str,
    pub body: &'static str,
}

/// One kind of email the server sends.
#[derive(Debug, PartialEq, Eq)]
pub struct EmailDef {
    /// Stored with saved texts and used in URLs. Never rename.
    pub key: &'static str,
    pub label: &'static str,
    /// When it is sent.
    pub description: &'static str,
    pub audience: EmailAudience,
    /// Not sent until an admin turns it on. The others are always sent:
    /// people can't sign in or notice a break-in without them.
    pub optional: bool,
    /// Besides [`SITE_VALUES`].
    pub values: &'static [EmailValue],
    /// The built-in text; English is always there.
    pub texts: &'static [EmailText],
}

impl EmailDef {
    /// Its own values, then the ones every email has.
    pub fn all_values(&self) -> impl Iterator<Item = &EmailValue> {
        self.values.iter().chain(&SITE_VALUES)
    }

    /// The built-in `(subject, body)` in the offered languages. The default
    /// language falls back to English, so it always has a text.
    #[must_use]
    pub fn built_in(&self, locales: &Locales) -> (Localized, Localized) {
        let mut subject = Localized::new();
        let mut body = Localized::new();
        for locale in locales.all() {
            let is_default = locale == locales.default_locale();
            let text = self.text(locale.as_str()).or_else(|| {
                is_default
                    .then(|| self.text("en").or(self.texts.first()))
                    .flatten()
            });
            if let Some(text) = text {
                subject.set(locale.as_str(), text.subject);
                body.set(locale.as_str(), text.body);
            }
        }
        (subject, body)
    }

    fn text(&self, locale: &str) -> Option<&EmailText> {
        self.texts.iter().find(|text| text.locale == locale)
    }

    /// Whether every language of a saved text still shows what it must. A
    /// later version may require a value that an old text lacks.
    pub(super) fn is_usable(&self, subject: &Localized, body: &Localized) -> bool {
        let required = || self.values.iter().filter(|value| value.required);
        !subject.is_empty()
            && !body.is_empty()
            && body
                .iter()
                .all(|(_, text)| required().all(|value| shows(text, value.name)))
    }
}

/// What an admin saved for one email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedEmail {
    pub key: String,
    /// Subject and body; `None`: the built-in text.
    pub text: Option<(Localized, Localized)>,
    /// Only used for optional emails.
    pub enabled: bool,
    pub revision: u32,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

/// An email as it is sent now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailTemplate {
    pub def: &'static EmailDef,
    pub subject: Localized,
    pub body: Localized,
    /// An admin replaced the built-in text.
    pub customised: bool,
    pub enabled: bool,
    /// 0 until it is first saved.
    pub revision: u32,
    pub updated_at: Option<DateTime<Utc>>,
}

impl EmailTemplate {
    #[must_use]
    pub(super) fn new(
        def: &'static EmailDef,
        saved: Option<SavedEmail>,
        locales: &Locales,
    ) -> Self {
        let enabled = !def.optional || saved.as_ref().is_some_and(|saved| saved.enabled);
        let revision = saved.as_ref().map_or(0, |saved| saved.revision);
        let updated_at = saved.as_ref().map(|saved| saved.updated_at);
        let text = saved
            .and_then(|saved| saved.text)
            .filter(|(subject, body)| def.is_usable(subject, body));
        let customised = text.is_some();
        let (subject, body) = text.unwrap_or_else(|| def.built_in(locales));
        Self {
            def,
            subject,
            body,
            customised,
            enabled,
            revision,
            updated_at,
        }
    }
}

/// The form, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmailInput {
    pub subject: Localized,
    pub body: Localized,
    pub enabled: bool,
    pub revision: u32,
}

impl EmailInput {
    /// The checked subject and body. Every problem at once, on `subject[en]`
    /// and `body[en]`.
    pub(super) fn validate(
        &self,
        def: &EmailDef,
        locales: &Locales,
    ) -> AppResult<(Localized, Localized)> {
        let (subject, body) = self.cleaned();
        let mut errors = FieldErrors::new();
        let subject = check_localized(
            &mut errors,
            "subject",
            subject,
            locales,
            true,
            MAX_SUBJECT_CHARS,
        );
        let body = check_localized(&mut errors, "body", body, locales, true, MAX_BODY_CHARS);
        for locale in locales.all() {
            let locale = locale.as_str();
            let (subject_text, body_text) = (subject.exact(locale), body.exact(locale));
            let mut problem = |name: &str, message: String| {
                let found = errors.entry(format!("{name}[{locale}]")).or_default();
                if !found.contains(&message) {
                    found.push(message);
                }
            };
            for (name, text) in [("subject", subject_text), ("body", body_text)] {
                for message in text.into_iter().flat_map(|text| bad_values(def, text)) {
                    problem(name, message);
                }
            }
            match (subject_text, body_text) {
                (Some(_), None) if self.body.exact(locale).is_none() => {
                    problem("body", "Write the text too, or clear the subject.".into());
                }
                (None, Some(_)) if self.subject.exact(locale).is_none() => {
                    problem(
                        "subject",
                        "Write the subject too, or clear the text.".into(),
                    );
                }
                _ => {}
            }
            if let Some(text) = body_text {
                for value in def.values.iter().filter(|value| value.required) {
                    if !shows(text, value.name) {
                        problem(
                            "body",
                            format!(
                                "Keep {{{{{}}}}} in the text: {}.",
                                value.name, value.description
                            ),
                        );
                    }
                }
            }
        }
        if errors.is_empty() {
            Ok((subject, body))
        } else {
            Err(AppError::Validation(errors))
        }
    }

    /// Subjects on one line, bodies with `\n` line ends.
    pub(super) fn cleaned(&self) -> (Localized, Localized) {
        let mut subject = Localized::new();
        for (locale, text) in self.subject.iter() {
            subject.set(
                locale,
                &text.split_whitespace().collect::<Vec<_>>().join(" "),
            );
        }
        let mut body = Localized::new();
        for (locale, text) in self.body.iter() {
            body.set(locale, &text.replace("\r\n", "\n"));
        }
        (subject, body)
    }
}

fn bad_values(def: &EmailDef, text: &str) -> Vec<String> {
    pieces(text)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Value(name) if def.all_values().all(|value| value.name != name) => Some(
                format!("This email has no value {{{{{name}}}}}. Use the ones listed."),
            ),
            Piece::Unclosed(_) => Some("Close every {{ with }}.".to_owned()),
            Piece::Plain(_) | Piece::Value(_) => None,
        })
        .collect()
}

/// An email in one language, filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailPreview {
    pub locale: String,
    pub language: String,
    pub subject: String,
    pub body: String,
}
