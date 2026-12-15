//! The media library: images uploaded once and reused in pages, FAQs,
//! notices, banners and pushes.
//!
//! - Each [`MediaItem`] is a public image in [`crate::files`] plus a title
//!   and alt text for admins. Its address is a library path
//!   (`/files/public/…`), which content stores as it is.
//! - Uploading the same bytes again returns the image already in the
//!   library instead of a copy.
//! - [`MediaUsage`] finds where an image is used, so one in use cannot be
//!   deleted.
//!
//! See `docs/features/media.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    MAX_ALT_CHARS, MAX_FILES_PER_UPLOAD, MAX_TITLE_CHARS, MAX_UPLOAD_BYTES, MediaEdit, MediaFilter,
    MediaItem, MediaUse, NewImage, UploadResult, UsedIn, default_title,
};
pub use repository::{MediaRepository, MediaUsage};
pub use service::{EDITED_ELSEWHERE, MediaService, in_use_message};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "media",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
