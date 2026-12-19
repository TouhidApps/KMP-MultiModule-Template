//! `GET /api/v1/faqs?locale=bn`: the active FAQs in order, for apps that
//! show them natively instead of opening `/faq`.
//!
//! - `locale` is the app's language; without it, `Accept-Language` decides.
//!   A FAQ not translated into it comes in the default language, with its
//!   own `locale` and `fallback: true`.
//! - `answerMd` is the Markdown subset; `answerHtml` is the same text
//!   rendered and safe to show in a web view. `url` opens `/faq`.
//! - Public and cached for 5 minutes, with an `ETag` (`If-None-Match` → 304)
//!   that changes with any edit, move or language.
//!
//! Docs: `docs/features/faqs.md`.

use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue, StatusCode,
        header::{ACCEPT_LANGUAGE, CACHE_CONTROL, ETAG, VARY},
        query_params,
        request::headers,
        response::{IntoResponse, Response},
        route,
    },
};

use crate::openapi::Operation;
use crate::{
    http::{Envelope, absolute_html, absolute_markdown, api_error, etag_of, not_modified},
    state::state,
    ui::{faq_path, markdown_html, shown_faqs},
};

#[query_params(error = bad_request)]
pub struct FaqQuery {
    locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct FaqDto {
    id: String,
    question: String,
    answer_md: String,
    answer_html: String,
    /// The language of this question and answer.
    locale: String,
    /// `true` when this FAQ is not written in the language asked for.
    fallback: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
struct FaqsDto {
    /// The language asked for, as the server understood it.
    locale: String,
    url: String,
    items: Vec<FaqDto>,
}

#[route(GET)]
pub async fn list_faqs(cx: &Cx) -> Result<Response> {
    let wanted = match query_params::<FaqQuery>(cx)?.locale.clone() {
        Some(locale) => locale,
        None => headers(cx)
            .get(ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned(),
    };
    let app = state(cx);
    let faqs = match app.faqs.active().await {
        Ok(faqs) => faqs,
        Err(error) => return api_error(error).into_response(cx),
    };
    let asked = app.site.locales.negotiate(&wanted).clone();
    let items: Vec<FaqDto> = faqs
        .iter()
        .zip(shown_faqs(cx, &faqs, &asked))
        .map(|(faq, shown)| FaqDto {
            id: faq.id.to_string(),
            answer_html: absolute_html(&app.site.base_url, &markdown_html(&shown.answer)),
            question: shown.question,
            answer_md: absolute_markdown(&app.site.base_url, &shown.answer),
            fallback: shown.locale != asked,
            locale: shown.locale.to_string(),
        })
        .collect();

    let mut parts = vec![asked.to_string()];
    for faq in &faqs {
        parts.push(format!("{}:{}:{}", faq.id, faq.revision, faq.position));
    }
    let tag = etag_of(&parts.iter().map(String::as_str).collect::<Vec<_>>());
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
    let dto = FaqsDto {
        url: format!("{}{}", app.site.base_url, faq_path(cx, &asked)),
        locale: asked.to_string(),
        items,
    };
    (cache_headers, Envelope::data(dto)).into_response(cx)
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/faqs", "content", "The FAQs, in order")
            .describe("`answerMd` is the Markdown subset; `answerHtml` is safe for a web view. Public, cached for 5 minutes.")
            .locale()
            .etag()
            .answers::<FaqsDto>(200),
    ]
}
