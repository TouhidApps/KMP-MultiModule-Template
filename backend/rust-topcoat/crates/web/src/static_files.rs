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
const LOGO: &str = include_str!("../assets/images/logo.svg");

/// URL of the compiled Tailwind stylesheet, versioned by its content hash.
pub const STYLESHEET_URL: &str = concat!("/static/app.css?v=", env!("APP_CSS_VERSION"));
pub const HTMX_URL: &str = "/static/htmx-2.0.10.min.js";
/// URL of the logo, versioned by its content hash.
pub const LOGO_URL: &str = concat!("/static/logo.svg?v=", env!("LOGO_VERSION"));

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

#[route(GET "/static/logo.svg")]
pub async fn logo(cx: &Cx) -> Result<StaticFile> {
    Ok(immutable("image/svg+xml", LOGO))
}
