mod common;

use std::sync::atomic::Ordering;

use common::TestApp;
use http::StatusCode;

#[tokio::test]
async fn health_is_ok_when_the_database_answers() {
    let app = TestApp::new().await;

    let response = app.get("/health", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["ok"], true);
}

#[tokio::test]
async fn health_is_unavailable_when_the_database_is_down() {
    let app = TestApp::new().await;
    app.health.0.store(false, Ordering::SeqCst);

    let response = app.get("/health", None).await;

    assert_eq!(response.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.json()["ok"], false);
}

#[tokio::test]
async fn cached_files_are_linked_with_a_content_version() {
    let app = TestApp::new().await;

    let page = app.get("/", None).await.body;

    // A long cache is only safe when the URL changes with the content:
    // a new logo or stylesheet must reach browsers that cached the old one.
    assert!(
        page.contains("/static/app.css?v="),
        "stylesheet is versioned"
    );
    assert!(page.contains("/static/logo.svg?v="), "logo is versioned");
}

#[tokio::test]
async fn static_files_are_served_with_long_cache() {
    let app = TestApp::new().await;

    for path in [
        "/static/app.css",
        "/static/htmx-2.0.10.min.js",
        "/static/logo.svg",
    ] {
        let response = app.get(path, None).await;
        assert_eq!(response.status, StatusCode::OK, "{path}");
        assert!(
            response
                .header("cache-control")
                .unwrap()
                .contains("immutable"),
            "{path}"
        );
    }
}
