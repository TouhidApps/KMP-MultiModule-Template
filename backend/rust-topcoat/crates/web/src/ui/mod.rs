//! The design system: every page is built from these components, so the
//! admin panel looks and behaves the same everywhere.
//!
//! Styling is Tailwind only. Class names must be literal strings in the
//! source (Tailwind scans `.rs` files at build time).
//!
//! # Mobile first
//!
//! Every page is designed for a phone first, then enlarged:
//!
//! - Unprefixed classes are the phone layout. `sm:` (640px), `md:` (768px)
//!   and `lg:` (1024px) only *add* to it. Never use desktop-first `max-*:`
//!   variants (`tests/mobile_first_test.rs` fails on them).
//! - One column by default; add columns with `sm:grid-cols-*` / `lg:grid-cols-*`.
//! - Tap targets are at least 44px tall on phones (`py-2.5` on inputs,
//!   `py-3` on buttons and links), and may shrink from `sm:` up.
//! - Inputs use `text-base` (16px) on phones so iOS does not zoom in.
//! - Tables: mark less important columns [`Column::secondary`] and repeat
//!   their content under the main cell with [`PHONE_ONLY`].
//! - Nothing depends on hover; every action is a visible button or link.
//!
//! # Theme (System / Light / Dark)
//!
//! Every page follows the visitor's theme without `dark:` classes
//! (`docs/features/web-theme.md`):
//!
//! - Use only the shared palettes: `slate`, `brand`, `rose`, `amber`,
//!   `emerald` and `white`. `styles/theme.css` gives each a dark value, and
//!   `tests/theme_test.rs` fails on any other colour.
//! - `bg-white` is a surface (dark in dark mode); `text-white` is text on a
//!   solid colour (always white).
//! - A panel that must look the same in both themes gets `theme-fixed`.
//!
//! # Motion
//!
//! Defined once in `styles/app.css` ("motion"), so pages get it for free:
//!
//! - Page content rises in on load; content htmx swaps in fades in; a thin
//!   bar shows while a request runs; buttons press in; the phone menu slides.
//! - Add `card-lift` to a card that links somewhere, and `data-animate` to an
//!   element htmx replaces that is not a row, form or alert.
//! - Keep it to 150–250ms and a few pixels. CSS only, no animation library.
//! - `prefers-reduced-motion: reduce` turns all of it off
//!   (`tests/motion_test.rs` checks this stays true).

mod auth_layout;
mod banner_view;
mod captcha;
mod captcha_image;
mod charts;
mod components;
mod consent_view;
mod contact_view;
mod error_log;
mod faq_view;
mod form;
mod form_feedback;
mod format;
mod landing_view;
mod layout;
mod legal_view;
mod library_picker;
mod markdown;
mod notice_view;
mod schedule;
mod shell;
mod site_layout;
mod site_texts;
mod table;
mod theme_view;

pub use auth_layout::{CARD, SignInMethod, TEXT_LINK, auth_page, sign_in_tabs, welcome};
pub use banner_view::{banner_card, banner_link_text, banner_thumb};
pub use captcha::{CaptchaInput, CaptchaTexts, ENGLISH_CAPTCHA, captcha_field};
pub use charts::{bar_percent, day_chart, share_list};
pub use components::{Tone, alert, badge, empty_state, page_header, stat_card};
pub use consent_view::{consent_banner, cookies_page, cookies_path};
pub use contact_view::{
    ContactForm, TRAP_FIELD, contact_form_on, contact_page, contact_path, contact_translations,
};
pub use error_log::{error_status_card, error_tone};
pub use faq_view::{faq_list, faq_page, faq_path, faq_translations, shown_faqs};
pub use form::{
    checkbox_field, first_error, localized_field, select_field, submit_button, text_field,
    textarea_field,
};
pub use form_feedback::{FormNotice, form_outcome, form_status};
pub use format::{date_time, file_size, number, relative_or_never};
pub use landing_view::{landing_page, landing_path, landing_translations};
pub use layout::{Seo, document, json_ld_script};
pub use legal_view::{
    legal_document, legal_or_builtin, legal_path, legal_translations, legal_version_path,
};
pub use library_picker::{media_picker, picked_input};
pub use markdown::{PROSE, markdown_html, prose};
pub use notice_view::notice_card;
pub use schedule::{
    ScheduleValues, StatusTab, pill_tabs, schedule_dates, schedule_fields, schedule_tone,
    status_tabs_for,
};
pub use shell::admin_shell;
pub use site_layout::{CTA, SECONDARY_BUTTON, article, site_page};
pub use site_texts::{SiteTexts, has_site_texts, site_texts};
pub use table::{Column, PHONE_ONLY, SECONDARY_CELL, data_table, load_more_row};
pub use theme_view::{ENGLISH_THEME, ThemeLabels, theme_switch};
