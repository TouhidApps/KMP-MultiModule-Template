//! The text of every email the server sends, editable by admins.
//!
//! - Each email is an [`EmailDef`]: its key, the values it can show
//!   (`{{code}}`) and a built-in text. [`catalog`] lists them all.
//! - Admins may replace the built-in text, per language. Values an email
//!   can't do without (the code, the reset link) must stay in the text.
//! - [`EmailService::send`] fills the text in and hands it to the mailer. A
//!   saved text that can't be read or used never blocks an email: the
//!   built-in text goes out.
//! - Emails are plain text: nothing a user typed can inject HTML.
//!
//! See `docs/features/emails.md`.

mod model;
pub mod permissions;
mod repository;
mod service;
mod text;

pub use model::{
    EmailAudience, EmailDef, EmailInput, EmailPreview, EmailTemplate, EmailText, EmailValue,
    MAX_BODY_CHARS, MAX_SUBJECT_CHARS, SITE_VALUES, SavedEmail,
};
pub use repository::EmailTemplateRepository;
pub use service::{EDITED_ELSEWHERE, EmailService};

/// Every email, in the order of the admin list: the app's, then the admins'.
#[must_use]
pub fn catalog() -> Vec<&'static EmailDef> {
    crate::users::account::EMAILS
        .iter()
        .chain(crate::auth::EMAILS)
        .chain(crate::app_errors::EMAILS)
        .copied()
        .collect()
}

/// The email with this key.
#[must_use]
pub fn find(key: &str) -> Option<&'static EmailDef> {
    catalog().into_iter().find(|def| def.key == key)
}

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "emails",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
