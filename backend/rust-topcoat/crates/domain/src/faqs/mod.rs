//! FAQs: questions and answers admins write once and show on the landing
//! page, at `/faq` and in the app.
//!
//! - Each FAQ has a question and an answer (safe Markdown,
//!   [`crate::shared::check_markdown`]) per language; the default language
//!   is required, others fall back to it.
//! - Admins set the order (move up or down) and hide a FAQ without
//!   deleting it (`active`).
//! - Many at once: CSV import with a preview, adding to the list or
//!   replacing it ([`import`]), and the same format as an export.
//!
//! See `docs/features/faqs.md`.

pub mod import;
mod model;
pub mod permissions;
mod repository;
mod service;

pub use import::{ImportMode, ImportPreview, ImportRow};
pub use model::{Faq, FaqInput, MAX_ANSWER_CHARS, MAX_FAQS, MAX_QUESTION_CHARS, Move};
pub use repository::FaqRepository;
pub use service::{EDITED_ELSEWHERE, FaqsService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "faqs",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
