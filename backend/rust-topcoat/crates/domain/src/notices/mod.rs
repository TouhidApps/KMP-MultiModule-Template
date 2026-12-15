//! Notices: announcements the app shows on its home screen, such as a new
//! feature, a service problem or a holiday schedule.
//!
//! - Each notice has a title and a body (safe Markdown) per language, an
//!   optional image, and a [`Severity`]: info, warning or critical.
//!   Critical notices cannot be dismissed in the app.
//! - It shows from `starts_at` until `ends_at` (no end: until hidden or
//!   ended), on every platform or the ones chosen.
//! - Its [`NoticeStatus`] (hidden, scheduled, live, ended) follows from
//!   those fields and the clock; nothing runs on a timer.
//!
//! See `docs/features/notices.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    MAX_BODY_CHARS, MAX_IMAGE_URL_CHARS, MAX_LIVE, MAX_TITLE_CHARS, Notice, NoticeFilter,
    NoticeInput, NoticeStatus, Severity, ValidNotice,
};
pub use repository::NoticeRepository;
pub use service::{EDITED_ELSEWHERE, NOT_LIVE, NoticesService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "notices",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
