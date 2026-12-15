//! Pages: content admins write once and show on the website and in the app,
//! such as About, a help page or a campaign page.
//!
//! - Each page has a URL slug (`about` → `/about`, `/bn/about`), a title, a
//!   short description for search engines and link previews, and a body in
//!   the safe Markdown subset ([`crate::shared::check_markdown`]), each per
//!   language. The default language is required, others fall back to it.
//! - A page is a draft until it is published. Drafts are only seen in the
//!   admin panel.
//! - Two admins editing one page at once: the second save is refused
//!   ([`EDITED_ELSEWHERE`]) instead of silently losing the first one.
//! - The Privacy policy and Terms have their own module, with versions and
//!   consent, so their slugs are reserved here.
//!
//! See `docs/features/pages.md`.

mod model;
pub mod permissions;
mod repository;
mod service;

pub use model::{
    MAX_BODY_CHARS, MAX_DESCRIPTION_CHARS, MAX_PAGES, MAX_SLUG_CHARS, MAX_TITLE_CHARS, Page,
    PageInput, PageSummary, RESERVED_SLUGS, check_slug,
};
pub use repository::PageRepository;
pub use service::{EDITED_ELSEWHERE, PagesService};

/// This feature in [`crate::registry::modules`].
pub const MODULE: crate::registry::Module = crate::registry::Module {
    key: "pages",
    permissions: permissions::GROUP,
    settings: &[],
    features: &[],
    jobs: &[],
    schedules: &[],
};
