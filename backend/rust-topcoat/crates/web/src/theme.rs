//! System / Light / Dark for the admin panel and the website
//! (`docs/features/web-theme.md`).
//!
//! - The choice is kept for a year in the `__Host-theme` cookie, which only
//!   the server reads; no cookie means [`Theme::System`].
//! - [`crate::ui::layout::document`] writes it on `<html data-theme>`.
//!   `styles/theme.css` turns the shared palettes dark for `dark`, and for
//!   `system` when the device is dark. Pages need no `dark:` classes: any
//!   page built from those palettes follows the theme, and
//!   `tests/theme_test.rs` refuses colours that have no dark version.
//! - `POST /theme` changes it ([`crate::app::_site::theme`]).

use topcoat::{
    context::Cx,
    cookie::{Cookie, Cookies, time},
};

use crate::auth::hardened_cookies;

/// The cookie's name, without the `__Host-` its jar adds.
pub const COOKIE: &str = "theme";
/// How long a choice is kept.
pub const MAX_AGE_DAYS: i64 = 365;

/// How pages are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Like the device: light or dark.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    /// Every choice, in the order the switch shows them.
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    /// The value in the cookie, the form and `<html data-theme>`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// `system`, `light` or `dark`; anything else is `None`.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.as_str() == value)
    }
}

/// This visitor's choice; [`Theme::System`] when they have not chosen.
#[must_use]
pub fn current(cx: &Cx) -> Theme {
    hardened_cookies(cx)
        .get(COOKIE)
        .and_then(|cookie| Theme::parse(cookie.value()))
        .unwrap_or_default()
}

/// Keeps the visitor's choice.
pub fn remember(cx: &Cx, theme: Theme) {
    hardened_cookies(cx).add(
        Cookie::build((COOKIE, theme.as_str()))
            .max_age(time::Duration::days(MAX_AGE_DAYS))
            .build(),
    );
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn values_round_trip_and_anything_else_is_refused() {
        for theme in Theme::ALL {
            assert_eq!(Theme::parse(theme.as_str()), Some(theme));
        }
        assert_eq!(Theme::parse("Dark"), None);
        assert_eq!(Theme::parse(""), None);
        assert_eq!(Theme::default(), Theme::System);
    }
}
