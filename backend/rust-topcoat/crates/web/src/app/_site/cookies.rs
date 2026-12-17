//! `GET /cookies`: which cookies the site uses, the visitor's choice, and
//! buttons to change it ([`crate::consent`]). `/bn/cookies` in another
//! language (`lang_or_slug/slug.rs`).

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};

use super::lang_or_slug::in_app_view;
use crate::{state::state, ui::cookies_page};

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let locale = state(cx).site.locales.default_locale().clone();
    let bare = in_app_view(cx)?;
    Ok(view! { cookies_page(locale: locale, bare: bare) })
}
