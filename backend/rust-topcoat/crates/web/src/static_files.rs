//! Static files embedded in the binary at compile time.
//!
//! URLs carry a version (content hash or library version), so browsers may
//! cache them forever. No asset bundling step and no CDN are needed.

use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderValue,
        header::{CACHE_CONTROL, CONTENT_TYPE},
        route,
    },
};

const IMMUTABLE: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");

const STYLESHEET: &str = include_str!(concat!(env!("OUT_DIR"), "/tailwind.css"));
const HTMX: &str = include_str!("../assets/js/vendor/htmx-2.0.10.min.js");
const ADMIN_JS: &str = include_str!("../assets/js/admin.js");
const LOGO: &str = include_str!("../assets/images/logo.svg");
const SHARE: &[u8] = include_bytes!("../assets/images/share.png");
const ICON_180: &[u8] = include_bytes!("../assets/images/icon-180.png");
const ICON_192: &[u8] = include_bytes!("../assets/images/icon-192.png");
const ICON_512: &[u8] = include_bytes!("../assets/images/icon-512.png");

/// URL of the compiled Tailwind stylesheet, versioned by its content hash.
pub const STYLESHEET_URL: &str = concat!("/static/app.css?v=", env!("APP_CSS_VERSION"));
pub const HTMX_URL: &str = "/static/htmx-2.0.10.min.js";
/// The admin panel's own script (`assets/js/admin.js`); never on public pages.
pub const ADMIN_JS_URL: &str = concat!("/static/admin.js?v=", env!("ADMIN_JS_VERSION"));
/// URL of the logo, versioned by its content hash.
pub const LOGO_URL: &str = concat!("/static/logo.svg?v=", env!("LOGO_VERSION"));
/// The picture of link previews when admins set none: 1200 × 630, as social
/// networks show them (they don't show SVG).
pub const SHARE_URL: &str = concat!("/static/share.png?v=", env!("SHARE_VERSION"));
/// The logo as square PNGs: the home screen icon on iPhone (180), and the
/// web app manifest's icons (192, 512).
pub const ICON_180_URL: &str = concat!("/static/icon-180.png?v=", env!("ICON_180_VERSION"));
pub const ICON_192_URL: &str = concat!("/static/icon-192.png?v=", env!("ICON_192_VERSION"));
pub const ICON_512_URL: &str = concat!("/static/icon-512.png?v=", env!("ICON_512_VERSION"));
pub const SHARE_WIDTH: &str = "1200";
pub const SHARE_HEIGHT: &str = "630";

type StaticFile = (
    [(topcoat::router::HeaderName, HeaderValue); 2],
    &'static str,
);

fn immutable(content_type: &'static str, body: &'static str) -> StaticFile {
    (
        [
            (CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (CACHE_CONTROL, IMMUTABLE),
        ],
        body,
    )
}

#[route(GET "/static/app.css")]
pub async fn stylesheet(cx: &Cx) -> Result<StaticFile> {
    Ok(immutable("text/css; charset=utf-8", STYLESHEET))
}

#[route(GET "/static/htmx-2.0.10.min.js")]
pub async fn htmx_script(cx: &Cx) -> Result<StaticFile> {
    Ok(immutable("text/javascript; charset=utf-8", HTMX))
}

#[route(GET "/static/admin.js")]
pub async fn admin_script(cx: &Cx) -> Result<StaticFile> {
    Ok(immutable("text/javascript; charset=utf-8", ADMIN_JS))
}

#[route(GET "/static/logo.svg")]
pub async fn logo(cx: &Cx) -> Result<StaticFile> {
    Ok(immutable("image/svg+xml", LOGO))
}

type PngFile = (
    [(topcoat::router::HeaderName, HeaderValue); 2],
    &'static [u8],
);

fn png(body: &'static [u8]) -> PngFile {
    (
        [
            (CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (CACHE_CONTROL, IMMUTABLE),
        ],
        body,
    )
}

#[route(GET "/static/share.png")]
pub async fn share_image(cx: &Cx) -> Result<PngFile> {
    Ok(png(SHARE))
}

#[route(GET "/static/icon-180.png")]
pub async fn icon_180(cx: &Cx) -> Result<PngFile> {
    Ok(png(ICON_180))
}

#[route(GET "/static/icon-192.png")]
pub async fn icon_192(cx: &Cx) -> Result<PngFile> {
    Ok(png(ICON_192))
}

#[route(GET "/static/icon-512.png")]
pub async fn icon_512(cx: &Cx) -> Result<PngFile> {
    Ok(png(ICON_512))
}
