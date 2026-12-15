//! `GET /faq`: every active FAQ in the default language. `/bn/faq` shows
//! the Bangla text (`lang_or_slug/slug.rs`); `?view=app` hides the site
//! frame for the app's browser. Admins edit them on `/admin/faqs`.

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};

use super::lang_or_slug::in_app_view;
use crate::{state::state, ui::faq_page};

#[page]
pub async fn page(cx: &Cx) -> Result<impl View> {
    let locale = state(cx).site.locales.default_locale().clone();
    let bare = in_app_view(cx)?;
    Ok(view! { faq_page(locale: locale, bare: bare) })
}
