//! `GET /{language}/{slug}`: a published page in one language, such as
//! `/bn/about` (see the parent module).

use topcoat::{
    Result,
    context::Cx,
    router::{module_param, page},
    view::{View, view},
};

use super::{cms_page, in_app_view, lang_or_slug};
use crate::{
    http::{ResultExt, to_http},
    state::state,
};

module_param!(pub slug: String else not_found);

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let Some(locale) = app.site.locales.find(lang_or_slug(cx)?).cloned() else {
        return Err(to_http(app_core::error::AppError::NotFound));
    };
    let page = app.pages.published(slug(cx)?).await.or_http()?;
    let bare = in_app_view(cx)?;
    Ok(view! { cms_page(page: page, locale: locale, bare: bare) })
}
