//! The Privacy policy and the Terms of service: versioned, and accepted by
//! app users.
//!
//! - Admins write a **draft** (from the current text, or a template with
//!   `{{PLACEHOLDERS}}`), then **publish** it, at once or from a date. A
//!   published version is final: fixing a typo is a new version that does
//!   not ask users again.
//! - The version **in effect** is the newest published one whose date has
//!   come. At most one version waits for its date (the *upcoming* one).
//! - A version that **requires acceptance** makes the app ask every signed-in
//!   user to accept it ([`must_accept`]). Each acceptance records the exact
//!   text (language and SHA-256) and where it happened.
//! - Pages are a separate module: these need versions, dates and consent.
//!
//! See `docs/features/legal.md`; the app side is the `kmp-legal-consent` skill.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    AcceptanceCount, AcceptanceSource, ConsentItem, DraftInput, LegalAcceptance, LegalDocType,
    LegalDocument, LegalVersion, MAX_BODY_CHARS, MAX_EFFECTIVE_DAYS, MAX_SUMMARY_CHARS,
    MAX_TITLE_CHARS, PublishInput, SHORT_NOTICE_DAYS, must_accept, placeholders,
};
pub use repository::LegalRepository;
pub use service::{AcceptRequest, EDITED_ELSEWHERE, LegalService, NOT_CURRENT};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "legal",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
