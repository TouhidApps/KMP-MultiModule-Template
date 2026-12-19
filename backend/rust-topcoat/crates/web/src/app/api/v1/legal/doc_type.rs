//! `GET /api/v1/legal/{type}?locale=bn` (`type`: `privacy` or `terms`): the
//! version in effect, and the next one when it is announced. Public.
//!
//! - `404 not_found` for an unknown type, `404 legal_not_published` before
//!   the first version is published (the website shows template text).
//! - `Cache-Control: public, max-age=300`, `ETag` and `304`.

use app_domain::legal::{LegalDocType, LegalVersion};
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
    http::{
        Envelope, absolute_html, absolute_markdown, api_error, api_error_with, etag_of,
        not_modified,
    },
    state::state,
    ui::{legal_path, markdown_html},
};

module_param!(pub doc_type: String else not_found);

#[query_params(error = bad_request)]
pub struct LegalQuery {
    pub locale: Option<String>,
}

/// The app's language: `?locale=`, else `Accept-Language`.
pub(crate) fn wanted_locale(cx: &Cx, query: &LegalQuery) -> String {
    query.locale.clone().unwrap_or_else(|| {
        headers(cx)
            .get(ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    })
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "LegalUpcoming")]
#[serde(rename_all = "camelCase")]
struct UpcomingDto {
    version: u32,
    effective_at: String,
    change_summary: Option<String>,
    requires_acceptance: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct LegalDto {
    #[serde(rename = "type")]
    doc_type: &'static str,
    id: String,
    version: u32,
    locale: String,
    fallback: bool,
    title: String,
    body_md: String,
    body_html: String,
    effective_at: String,
    published_at: String,
    url: String,
    upcoming: Option<UpcomingDto>,
}

fn rfc3339(at: Option<chrono::DateTime<chrono::Utc>>) -> String {
    at.map(|at| at.to_rfc3339_opts(SecondsFormat::Secs, true))
        .unwrap_or_default()
}

fn non_empty(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

fn to_dto(
    cx: &Cx,
    current: &LegalVersion,
    upcoming: Option<&LegalVersion>,
    wanted: &str,
) -> LegalDto {
    let app = state(cx);
    let locales = &app.site.locales;
    let shown = app.legal.shown_locale(current, wanted);
    let body = current.body.get(&shown, locales).to_owned();
    LegalDto {
        doc_type: current.doc_type.as_str(),
        id: current.id.to_string(),
        version: current.version,
        fallback: shown != *locales.negotiate(wanted),
        title: current.title.get(&shown, locales).to_owned(),
        body_html: absolute_html(&app.site.base_url, &markdown_html(&body)),
        body_md: absolute_markdown(&app.site.base_url, &body),
        effective_at: rfc3339(current.effective_at),
        published_at: rfc3339(current.published_at),
        url: format!(
            "{}{}",
            app.site.base_url,
            legal_path(cx, current.doc_type, &shown)
        ),
        upcoming: upcoming.map(|next| UpcomingDto {
            version: next.version,
            effective_at: rfc3339(next.effective_at),
            change_summary: non_empty(next.change_summary.get(&shown, locales)),
            requires_acceptance: next.requires_acceptance,
        }),
        locale: shown.to_string(),
    }
}

#[route(GET)]
pub async fn get_legal(cx: &Cx) -> Result<Response> {
    let Ok(kind) = doc_type(cx)?.parse::<LegalDocType>() else {
        return api_error(app_core::error::AppError::NotFound).into_response(cx);
    };
    let wanted = wanted_locale(cx, query_params::<LegalQuery>(cx)?);
    let document = match state(cx).legal.document(kind).await {
        Ok(document) => document,
        Err(error) => return api_error(error).into_response(cx),
    };
    let Some(current) = &document.current else {
        return api_error_with(
            StatusCode::NOT_FOUND,
            "legal_not_published",
            "No version has been published yet.",
        )
        .into_response(cx);
    };
    let dto = to_dto(cx, current, document.upcoming.as_ref(), &wanted);
    let next = document
        .upcoming
        .as_ref()
        .map(|next| next.id.to_string())
        .unwrap_or_default();
    let tag = etag_of(&[&dto.id, &dto.locale, &next]);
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
        Operation::get(
            "/api/v1/legal/{doc_type}",
            "legal",
            "The privacy policy or terms in effect",
        )
        .describe("And the next version when it is announced. Public, cached for 5 minutes.")
        .path_param("doc_type", "`privacy` or `terms`.")
        .locale()
        .etag()
        .answers::<LegalDto>(200)
        .error(404, "`not_found`: unknown type")
        .error(404, "`legal_not_published`: no version published yet"),
    ]
}
