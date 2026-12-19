//! `GET /api/v1/notices?platform=android&locale=bn`: the notices the app
//! shows now, most important first (critical, warning, info; newest first
//! within each). At most 20.
//!
//! - `platform` (`android`, `ios`, `desktop`, `web`) adds the notices meant
//!   for that platform; without it, only those for every platform come.
//! - `locale` is the app's language; without it, `Accept-Language` decides.
//!   A notice not translated into it comes in the default language, with
//!   its own `locale` and `fallback: true`.
//! - `dismissible: false` (critical): the app shows no close button. The
//!   app remembers dismissed `id`s itself.
//! - Public and cached for 1 minute, with an `ETag` (`If-None-Match` → 304)
//!   that changes when a notice starts, ends, changes or is hidden.
//!
//! Docs: `docs/features/notices.md`.

use app_domain::{app_status::Platform, notices::Notice};
use chrono::{DateTime, SecondsFormat, Utc};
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
    http::{
        Envelope, absolute_html, absolute_image, absolute_markdown, api_error, etag_of,
        not_modified,
    },
    state::state,
    ui::markdown_html,
};

#[query_params(error = bad_request)]
pub struct NoticeQuery {
    platform: Option<String>,
    locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct NoticeDto {
    id: String,
    severity: &'static str,
    dismissible: bool,
    title: String,
    body_md: String,
    body_html: String,
    image_url: Option<String>,
    starts_at: String,
    ends_at: Option<String>,
    /// The language of this title and body.
    locale: String,
    /// `true` when this notice is not written in the language asked for.
    fallback: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
struct NoticesDto {
    items: Vec<NoticeDto>,
}

fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn to_dto(cx: &Cx, notice: &Notice, wanted: &str) -> NoticeDto {
    let locales = &state(cx).site.locales;
    let base = &state(cx).site.base_url;
    let asked = locales.negotiate(wanted);
    let translated =
        notice.title.exact(asked.as_str()).is_some() && notice.body.exact(asked.as_str()).is_some();
    let shown = if translated {
        asked.clone()
    } else {
        locales.default_locale().clone()
    };
    let body = notice.body.get(&shown, locales).to_owned();
    NoticeDto {
        id: notice.id.to_string(),
        severity: notice.severity.as_str(),
        dismissible: notice.severity.dismissible(),
        title: notice.title.get(&shown, locales).to_owned(),
        body_html: absolute_html(base, &markdown_html(&body)),
        body_md: absolute_markdown(base, &body),
        image_url: notice
            .image_url
            .as_deref()
            .map(|url| absolute_image(base, url)),
        starts_at: rfc3339(notice.starts_at),
        ends_at: notice.ends_at.map(rfc3339),
        fallback: shown != *asked,
        locale: shown.to_string(),
    }
}

#[route(GET)]
pub async fn list_notices(cx: &Cx) -> Result<Response> {
    let query = query_params::<NoticeQuery>(cx)?;
    let platform = match query
        .platform
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(str::parse::<Platform>)
        .transpose()
    {
        Ok(platform) => platform,
        Err(error) => return api_error(error).into_response(cx),
    };
    let wanted = query.locale.clone().unwrap_or_else(|| {
        headers(cx)
            .get(ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    });
    let notices = match state(cx).notices.live_for(platform).await {
        Ok(notices) => notices,
        Err(error) => return api_error(error).into_response(cx),
    };
    let items: Vec<NoticeDto> = notices
        .iter()
        .map(|notice| to_dto(cx, notice, &wanted))
        .collect();

    let locale = state(cx).site.locales.negotiate(&wanted).to_string();
    let mut parts = vec![locale, platform.map_or("all", Platform::as_str).to_owned()];
    parts.extend(
        notices
            .iter()
            .map(|notice| format!("{}:{}", notice.id, notice.revision)),
    );
    let tag = etag_of(&parts.iter().map(String::as_str).collect::<Vec<_>>());
    let cache_headers = [
        (
            ETAG,
            HeaderValue::from_str(&tag).expect("hex is a valid header"),
        ),
        (
            CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=60"),
        ),
        (VARY, HeaderValue::from_static("Accept-Language")),
    ];
    if not_modified(cx, &tag) {
        return (StatusCode::NOT_MODIFIED, cache_headers).into_response(cx);
    }
    (cache_headers, Envelope::data(NoticesDto { items })).into_response(cx)
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/notices", "content", "The notices to show now")
            .describe("Most important first, at most 20. `dismissible: false` (critical) has no close button. Public, cached for 1 minute.")
            .query("platform", "`android`, `ios`, `desktop` or `web`: adds the notices meant for it.")
            .locale()
            .etag()
            .answers::<NoticesDto>(200),
    ]
}
