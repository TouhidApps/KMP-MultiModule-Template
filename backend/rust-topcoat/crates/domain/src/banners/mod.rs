//! Promo banners: images the app shows in fixed places (the top of home,
//! the home feed, the More screen), each with an optional link.
//!
//! - Each banner has an image and alt text per language, so a banner with
//!   words in the picture can be drawn once per language.
//! - Its link opens a web page (`https://…`) or an app screen (`app:…`).
//! - Banners in one [`Placement`] show by `priority` (higher first); the
//!   app rotates them.
//! - It shows from `starts_at` until `ends_at`, on every platform or the
//!   ones chosen; its status follows from those and the clock.
//! - The app reports taps, so each banner has a click count.
//!
//! See `docs/features/banners.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    Banner, BannerFilter, BannerInput, BannerLink, BannerStatus, MAX_IMAGE_URL_CHARS,
    MAX_LINK_CHARS, MAX_LIVE, MAX_PRIORITY, MAX_TITLE_CHARS, Placement, ValidBanner,
};
pub use repository::BannerRepository;
pub use service::{BannersService, EDITED_ELSEWHERE, NOT_LIVE};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "banners",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
