//! `GET /{language}/{slug}`: a published page in one language, such as
//! `/bn/about` (see the parent module). `/bn/privacy` and `/bn/terms` show
//! the legal documents in that language, and `/bn/faq` the FAQs,
//! `/bn/contact` the contact form, `/bn/cookies` the cookie choice.

use app_domain::legal::LegalDocType;
use topcoat::{
    Result,
    context::Cx,
    router::{module_param, page},
    view::{View, ViewExt, view},
};

use super::{cms_page, in_app_view, lang_or_slug};
use crate::{
    app::_site::contact::form_from_query,
    http::{ResultExt, to_http},
    state::state,
    ui::{contact_page, cookies_page, faq_page, legal_or_builtin},
};

module_param!(pub slug: String else not_found);

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let Some(locale) = app.site.locales.find(lang_or_slug(cx)?).cloned() else {
        return Err(to_http(app_core::error::AppError::NotFound));
    };
    let bare = in_app_view(cx)?;
    if slug(cx)? == "faq" {
        return Ok(view! { faq_page(locale: locale, bare: bare) }.boxed());
    }
    if slug(cx)? == "cookies" {
        return Ok(view! { cookies_page(locale: locale, bare: bare) }.boxed());
    }
    if slug(cx)? == "contact" {
        let form = form_from_query(cx)?;
        return Ok(view! { contact_page(locale: locale, form: form, bare: bare) }.boxed());
    }
    if let Ok(doc_type) = slug(cx)?.parse::<LegalDocType>() {
        return Ok(
            view! { legal_or_builtin(doc_type: doc_type, locale: locale, bare: bare) }.boxed(),
        );
    }
    let page = app.pages.published(slug(cx)?).await.or_http()?;
    Ok(view! { cms_page(page: page, locale: locale, bare: bare) }.boxed())
}
