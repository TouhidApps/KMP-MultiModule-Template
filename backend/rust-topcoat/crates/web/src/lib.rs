//! The Topcoat web application.
//!
//! - [`app`]: file-based routes. The module tree *is* the URL tree.
//! - [`modules`]: what each feature adds to the sidebar (the module registry).
//! - [`dashboard`]: what each feature shows on the dashboard.
//! - [`ui`]: the design system (layout, sidebar shell, tables, forms, badges).
//! - [`state`]: services shared by every request (the composition root).
//! - [`auth`]: who is signed in.
//! - [`jobs`]: background job handlers and the worker loops.
//! - [`http`]: maps domain errors to HTML and JSON responses.
//!
//! [`router`] is public so `tests/` can drive the app without a network socket.

// Views nest one async future per component; a form page with translated
// image fields and the media picker goes past the default depth of 128.
#![recursion_limit = "256"]

pub mod app;
pub mod auth;
pub mod consent;
pub mod dashboard;
pub mod demo;
pub mod healthcheck;
pub mod http;
pub mod jobs;
pub mod landing_cache;
pub mod modules;
pub mod openapi;
mod sign_in_log;
pub mod state;
pub mod static_files;
pub mod theme;
pub mod ui;

use topcoat::{
    cookie::CookieLayer,
    router::{Router, TrustedProxies},
};

pub use state::AppState;

/// Builds the complete router for `state`.
#[must_use]
pub fn router(state: AppState) -> Router {
    router_behind(state, &[])
}

/// [`router`] behind reverse proxies (`TRUSTED_PROXIES`): `client_ip` reads
/// the client's address from their `X-Forwarded-For` header.
pub fn router_behind(state: AppState, trusted_proxies: &[String]) -> Router {
    app::routes()
        .trusted_proxies(TrustedProxies::new().networks(trusted_proxies.iter().map(String::as_str)))
        .with(state)
        .layer(CookieLayer::new())
        .layer(http::NoIndexOutsideProd)
        // Last, so it runs around everything else.
        .layer(http::RequestLog)
        .route(static_files::stylesheet)
        .route(static_files::htmx_script)
        .route(static_files::admin_script)
        .route(static_files::logo)
        .route(static_files::share_image)
        .route(static_files::icon_180)
        .route(static_files::icon_192)
        .route(static_files::icon_512)
        .route(app::_site::web_manifest)
        .route(app::_site::app_ads)
        .route(demo::flowers)
        .route(app::_site::robots)
        .route(app::_site::sitemap)
        .build()
}
