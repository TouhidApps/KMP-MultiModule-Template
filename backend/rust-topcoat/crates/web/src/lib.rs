//! The Topcoat web application.
//!
//! - [`app`]: file-based routes. The module tree *is* the URL tree.
//! - [`modules`]: what each feature adds to the sidebar (the module registry).
//! - [`ui`]: the design system (layout, sidebar shell, tables, forms, badges).
//! - [`state`]: services shared by every request (the composition root).
//! - [`auth`]: who is signed in.
//! - [`jobs`]: background job handlers and the worker loops.
//! - [`http`]: maps domain errors to HTML and JSON responses.
//!
//! [`router`] is public so `tests/` can drive the app without a network socket.

pub mod app;
pub mod auth;
pub mod http;
pub mod jobs;
pub mod modules;
pub mod state;
pub mod static_files;
pub mod ui;

use topcoat::{cookie::CookieLayer, router::Router};

pub use state::AppState;

/// Builds the complete router for `state`.
#[must_use]
pub fn router(state: AppState) -> Router {
    app::routes()
        .with(state)
        .layer(CookieLayer::new())
        .route(static_files::stylesheet)
        .route(static_files::htmx_script)
        .route(static_files::logo)
        .route(app::_site::robots)
        .route(app::_site::sitemap)
        .build()
}
