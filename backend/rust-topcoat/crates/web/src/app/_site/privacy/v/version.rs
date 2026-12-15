//! `GET /privacy/v/{version}`: one published version, current or not, so
//! anyone can read the exact text a user accepted.

use app_domain::legal::LegalDocType;
use topcoat::{
    Result,
    context::Cx,
    router::{href, module_param, page},
    view::{View, view},
};

use crate::{
    app::_site::lang_or_slug::in_app_view,
    http::{ResultExt, to_http},
    state::state,
    ui::legal_document,
};

module_param!(pub version: u32 else not_found);

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let document = app.legal.document(LegalDocType::Privacy).await.or_http()?;
    let Some(shown) = document.version(*version(cx)?).cloned() else {
        return Err(to_http(app_core::error::AppError::NotFound));
    };
    let locale = app.site.locales.default_locale().clone();
    let bare = in_app_view(cx)?;
    Ok(view! { legal_document(document: document, shown: shown, locale: locale, bare: bare) })
}

/// `/privacy/v/{number}`.
#[must_use]
pub fn path(cx: &Cx, number: u32) -> String {
    href!(show, version: number).resolve(cx)
}
