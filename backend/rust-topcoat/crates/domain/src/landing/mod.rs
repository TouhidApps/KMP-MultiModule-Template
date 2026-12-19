//! The text and picture of the landing page (`/`), written by admins.
//!
//! - One [`LandingContent`], with every text per language.
//! - A field that is empty shows the built-in text
//!   ([`LandingContent::built_in`]), so a new project has a full page at once.
//!   A field saved unchanged is stored empty and follows the built-in text.
//! - Store links come from App status and questions from FAQs; they are not
//!   kept here.
//!
//! See `docs/features/landing-page.md`.

mod built_in;
mod model;
pub mod permissions;
mod repository;
mod service;
pub mod settings;

pub use model::{
    DETAIL_POINTS, Detail, Feature, Landing, LandingContent, LandingSection, MAX_DETAILS,
    MAX_FEATURES, MAX_IMAGE_URL_CHARS, MAX_LINK_CHARS, MAX_SCREENSHOTS, MAX_STATS, MAX_STEPS,
    Screenshot, Stat, Step, is_button_link,
};
pub use repository::LandingRepository;
pub use service::{EDITED_ELSEWHERE, LandingService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "landing",
    permissions: permissions::GROUP,
    settings: settings::ALL,
    features: &[],
    jobs: &[],
    schedules: &[],
};
