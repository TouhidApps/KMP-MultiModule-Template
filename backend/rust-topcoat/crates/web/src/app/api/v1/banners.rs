//! `GET /api/v1/banners?platform=android&placement=home_top&locale=bn`: the
//! banners the app shows now, by placement, then priority (higher first),
//! then newest start. At most 30.
//!
//! - `platform` (`android`, `ios`, `desktop`, `web`) adds the banners meant
//!   for that platform; without it, only those for every platform come.
//! - `placement` (`home_top`, `home_feed`, `more`) keeps one placement.
//! - `locale` is the app's language; without it, `Accept-Language` decides.
//!   A banner's alt text and image come in that language when it has both,
//!   otherwise in the default language, with `fallback: true`.
//! - `linkType` is `web` (open `link` in the in-app browser), `screen`
//!   (open the app route `link`) or `null`.
//! - Public and cached for 1 minute, with an `ETag` (`If-None-Match` → 304).
//!   Click counts are not part of it, so a tap doesn't refetch banners.
//!
//! `POST /api/v1/banners/{id}/clicks` (`banners/banner_id.rs`) counts a tap.
//!
//! Docs: `docs/features/banners.md`.

pub mod banner_id;

use app_domain::{
    app_status::Platform,
    banners::{Banner, BannerLink, Placement},
};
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
    http::{Envelope, absolute_image, api_error, etag_of, not_modified},
    state::state,
};

#[query_params(error = bad_request)]
pub struct BannerQuery {
    platform: Option<String>,
    placement: Option<String>,
    locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct BannerDto {
    id: String,
    placement: &'static str,
    priority: u8,
    /// Alt text.
    title: String,
    image_url: String,
    link_type: Option<&'static str>,
    /// The URL, or the app route without `app:`.
    link: Option<String>,
    starts_at: String,
    ends_at: Option<String>,
    locale: String,
    fallback: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
struct BannersDto {
    items: Vec<BannerDto>,
}

fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn to_dto(cx: &Cx, banner: &Banner, wanted: &str) -> BannerDto {
    let locales = &state(cx).site.locales;
    let asked = locales.negotiate(wanted);
    let translated = banner.title.exact(asked.as_str()).is_some()
        && banner.image_url.exact(asked.as_str()).is_some();
    let shown = if translated {
        asked.clone()
    } else {
        locales.default_locale().clone()
    };
    BannerDto {
        id: banner.id.to_string(),
        placement: banner.placement.as_str(),
        priority: banner.priority,
        title: banner.title.get(&shown, locales).to_owned(),
        image_url: absolute_image(
            &state(cx).site.base_url,
            banner.image_url.get(&shown, locales),
        ),
        link_type: banner.link.as_ref().map(BannerLink::kind),
        link: banner.link.as_ref().map(|link| link.target().to_owned()),
        starts_at: rfc3339(banner.starts_at),
        ends_at: banner.ends_at.map(rfc3339),
        fallback: shown != *asked,
        locale: shown.to_string(),
    }
}

/// `platform` and `placement` from the query; empty means not given.
fn filters(
    query: &BannerQuery,
) -> app_core::error::AppResult<(Option<Platform>, Option<Placement>)> {
    let platform = query
        .platform
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(str::parse::<Platform>)
        .transpose()?;
    let placement = query
        .placement
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(str::parse::<Placement>)
        .transpose()?;
    Ok((platform, placement))
}

#[route(GET)]
pub async fn list_banners(cx: &Cx) -> Result<Response> {
    let query = query_params::<BannerQuery>(cx)?;
    let (platform, placement) = match filters(query) {
        Ok(filters) => filters,
        Err(error) => return api_error(error).into_response(cx),
    };
    let wanted = query.locale.clone().unwrap_or_else(|| {
        headers(cx)
            .get(ACCEPT_LANGUAGE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    });
    let banners = match state(cx).banners.live_for(platform, placement).await {
        Ok(banners) => banners,
        Err(error) => return api_error(error).into_response(cx),
    };
    let items: Vec<BannerDto> = banners
        .iter()
        .map(|banner| to_dto(cx, banner, &wanted))
        .collect();

    let mut parts = vec![
        state(cx).site.locales.negotiate(&wanted).to_string(),
        platform.map_or("all", Platform::as_str).to_owned(),
        placement.map_or("all", Placement::as_str).to_owned(),
    ];
    parts.extend(
        banners
            .iter()
            .map(|banner| format!("{}:{}", banner.id, banner.revision)),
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
    (cache_headers, Envelope::data(BannersDto { items })).into_response(cx)
}

/// This route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/v1/banners", "content", "The promo banners to show now")
            .describe("By placement, then priority, then newest start; at most 30. `linkType`: `web` (open `link` in the in-app browser), `screen` (an app route) or `null`. Public, cached for 1 minute.")
            .query("platform", "`android`, `ios`, `desktop` or `web`: adds the banners meant for it.")
            .query("placement", "`home_top`, `home_feed` or `more`: keeps one placement.")
            .locale()
            .etag()
            .answers::<BannersDto>(200),
    ]
}
