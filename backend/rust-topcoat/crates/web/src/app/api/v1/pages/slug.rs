//! `GET /api/v1/pages/{slug}?locale=bn`: a published page, for apps that
//! show it natively instead of opening the website.
//!
//! - `locale` is the app's language; without it, `Accept-Language` decides.
//!   A page not translated into it comes in the default language with
//!   `fallback: true`.
//! - `bodyMd` is the Markdown subset; `bodyHtml` is the same text rendered
//!   and safe to show in a web view. `url` opens the page on the website.
//! - Public and cached for 5 minutes, with an `ETag` (`If-None-Match` → 304).
//! - Drafts and unknown slugs: `404 not_found`.
//!
//! Docs: `docs/features/pages.md`.

use app_domain::pages::Page;
use chrono::SecondsFormat;
use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue, StatusCode,
        header::{ACCEPT_LANGUAGE, CACHE_CONTROL, ETAG, VARY},
        module_param, query_params,
        request::headers,
        response::{IntoResponse, Response},
        route,
    },
};

use crate::openapi::Operation;
use crate::{
    app::_site::lang_or_slug::page_path,
    http::{Envelope, absolute_html, absolute_markdown, api_error, etag_of, not_modified},
    state::state,
    ui::markdown_html,
};

module_param!(pub slug: String else not_found);

#[query_params(error = bad_request)]
pub struct PageQuery {
    locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PageDto {
    slug: String,
    /// The language of `title`, `description` and the body.
    locale: String,
    /// `true` when the page is not written in the language asked for.
    fallback: bool,
    title: String,
    description: String,
    body_md: String,
    body_html: String,
    url: String,
    updated_at: String,
}

fn to_dto(cx: &Cx, page: &Page, wanted: &str) -> PageDto {
    let locales = &state(cx).site.locales;
    let asked = locales.negotiate(wanted);
    let shown = if page.body.exact(asked.as_str()).is_some() {
        asked.clone()
    } else {
        locales.default_locale().clone()
    };
    let body = page.body.get(&shown, locales).to_owned();
    PageDto {
        slug: page.slug.clone(),
        locale: shown.to_string(),
        fallback: shown != *asked,
        title: page.title.get(&shown, locales).to_owned(),
        description: page.description.get(&shown, locales).to_owned(),
        body_html: absolute_html(&state(cx).site.base_url, &markdown_html(&body)),
        body_md: absolute_markdown(&state(cx).site.base_url, &body),
        url: format!(
            "{}{}",
            state(cx).site.base_url,
            page_path(cx, &page.slug, &shown)
        ),
        updated_at: page.updated_at.to_rfc3339_opts(SecondsFormat::Secs, true),
    }
}

/// Changes with every save and with the language served.
fn etag(page: &Page, locale: &str) -> String {
    etag_of(&[&page.id.to_string(), &page.revision.to_string(), locale])
}

#[route(GET)]
pub async fn get_page(cx: &Cx) -> Result<Response> {
    let wanted = match query_params::<PageQuery>(cx)?.locale.clone() {
        Some(locale) => locale,
        None => headers(cx)
            .get(ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned(),
    };
    let page = match state(cx).pages.published(slug(cx)?).await {
        Ok(page) => page,
        Err(error) => return api_error(error).into_response(cx),
    };
    let dto = to_dto(cx, &page, &wanted);
    let tag = etag(&page, &dto.locale);
    let cache_headers = [
        (
            ETAG,
            HeaderValue::from_str(&tag).expect("hex is a valid header"),
        ),
        (
            CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=300"),
        ),
        (VARY, HeaderValue::from_static("Accept-Language")),
    ];
    if not_modified(cx, &tag) {
        return (StatusCode::NOT_MODIFIED, cache_headers).into_response(cx);
    }
    (cache_headers, Envelope::data(dto)).into_response(cx)
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/pages/{slug}", "content", "A published page")
            .describe("`bodyMd` is the Markdown subset; `bodyHtml` is safe for a web view; `url` opens it on the website. Public, cached for 5 minutes.")
            .path_param("slug", "The page's address, e.g. `about`.")
            .locale()
            .etag()
            .answers::<PageDto>(200)
            .error(404, "`not_found`: a draft or an unknown slug"),
    ]
}
