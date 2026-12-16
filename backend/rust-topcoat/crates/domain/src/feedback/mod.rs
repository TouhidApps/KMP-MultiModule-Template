//! Feedback: what people write to the team from the app and the
//! website's contact form, with the phone it came from and an optional
//! screenshot.
//!
//! - Anyone may send it, signed in or not, so sending is limited per sender
//!   and per address, and screenshots are private files.
//! - Admins move it from new to in progress to resolved (or dismissed) and
//!   keep private notes, which the sender never sees.
//! - Feedback of a deleted account is deleted too ([`FeedbackService::delete_orphans`]).
//!
//! See `docs/features/feedback.md`.

mod cleanup;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use cleanup::{CleanupFeedback, FEEDBACK_CLEANUP, FEEDBACK_CLEANUP_HOURLY};
pub use model::{
    Feedback, FeedbackCategory, FeedbackDevice, FeedbackFilter, FeedbackInput, FeedbackNote,
    FeedbackSource, FeedbackStatus, MAX_MESSAGE_CHARS, MAX_NOTE_CHARS, MIN_MESSAGE_CHARS,
    Screenshot, Sender,
};
pub use repository::FeedbackRepository;
pub use service::{FeedbackDetails, FeedbackService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "feedback",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[FEEDBACK_CLEANUP],
    schedules: &[FEEDBACK_CLEANUP_HOURLY],
};
