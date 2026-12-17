//! The landing page cache (roadmap 6.1b): `/` from memory, `ETag` and `304`,
//! a change shows on the next visit, other servers catch up.

mod common;

use std::sync::atomic::Ordering;

use app_core::locale::Localized;
use app_domain::{app_status::Platform, auth::AdminStatus, landing::LandingContent};
use common::TestApp;
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

fn title(text: &str) -> LandingContent {
    LandingContent {
        hero_title: Localized::new().with("en", text),
        ..LandingContent::default()
    }
}

/// A save on another server: straight to the database, not through this
/// server's admin pages.
async fn save_elsewhere(app: &TestApp, revision: u32, text: &str) {
    let owner = app
        .fakes
        .add_admin("other-server@example.com", AdminStatus::Active)
        .await
        .actor();
    app.fakes
        .landing_service()
        .save(&owner, revision, title(text))
        .await
        .unwrap();
}

async fn get_if_none_match(app: &TestApp, etag: &str) -> common::TestResponse {
    app.send(
        Request::builder()
            .method(Method::GET)
            .uri("http://localhost/")
            .header(header::HOST, "localhost")
            .header(header::IF_NONE_MATCH, etag)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn visits_are_answered_from_memory() {
    let app = TestApp::new().await;

    let first = app.get("/", None).await;
    let reads_after_first = app.fakes.landing.reads.load(Ordering::SeqCst);
    for _ in 0..5 {
        app.get("/", None).await;
    }

    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(reads_after_first, 1);
    assert_eq!(app.fakes.landing.reads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn browsers_ask_every_time_and_get_304_while_nothing_changed() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let first = app.get("/", None).await;
    let etag = first.header("etag").expect("an ETag").to_owned();
    let unchanged = get_if_none_match(&app, &etag).await;
    app.post_form(
        "/admin/landing/save",
        "revision=0&hero_title%5Ben%5D=Fresh+title",
        Some(&cookie),
        true,
    )
    .await;
    let changed = get_if_none_match(&app, &etag).await;

    assert_eq!(first.header("cache-control"), Some("no-cache"));
    assert!(
        first
            .header("content-type")
            .unwrap()
            .starts_with("text/html")
    );
    assert_eq!(unchanged.status, StatusCode::NOT_MODIFIED);
    assert_eq!(unchanged.body, "");
    assert_eq!(unchanged.header("etag"), Some(etag.as_str()));
    assert_eq!(changed.status, StatusCode::OK);
    assert!(changed.body.contains("Fresh title"));
    assert_ne!(changed.header("etag"), Some(etag.as_str()));
}

#[tokio::test]
async fn changes_to_faqs_store_links_and_settings_show_on_the_next_visit() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.get("/", None).await;

    app.post_form(
        "/admin/faqs/new",
        "question%5Ben%5D=Is+it+cached%3F&answer%5Ben%5D=Yes.&active=true",
        Some(&cookie),
        true,
    )
    .await;
    let with_faq = app.get("/", None).await;
    app.post_form(
        "/admin/app-status/release-policy",
        "platform=android&latest_version=1.0.0&latest_build=1&min_supported_build=1&remind_after_hours=24&store_url=https%3A%2F%2Fplay.google.com%2Fstore%2Fapps%2Fdetails%3Fid%3Dbd.kmp.app",
        Some(&cookie),
        true,
    )
    .await;
    let with_store = app.get("/", None).await;

    assert!(with_faq.body.contains("Is it cached?"));
    assert!(with_store.body.contains("href=\"/go/android\""));
}

#[tokio::test]
async fn another_servers_save_shows_after_the_next_check() {
    let app = TestApp::new().await;
    app.get("/", None).await;

    save_elsewhere(&app, 0, "Saved elsewhere").await;
    let before_check = app.get("/", None).await;
    let changed = app.landing_cache.check().await;
    let after_check = app.get("/", None).await;
    let unchanged = app.landing_cache.check().await;

    assert!(!before_check.body.contains("Saved elsewhere"));
    assert!(changed, "the check saw the change");
    assert!(after_check.body.contains("Saved elsewhere"));
    assert!(!unchanged);
}

#[tokio::test]
async fn store_links_set_elsewhere_are_caught_up_too() {
    let app = TestApp::new().await;
    app.get("/", None).await;

    app.set_store_url(
        Platform::Android,
        "https://play.google.com/store/apps/details?id=bd.kmp.app",
    )
    .await;
    app.landing_cache.check().await;

    assert!(
        app.get("/", None)
            .await
            .body
            .contains("href=\"/go/android\"")
    );
}

#[tokio::test]
async fn without_the_database_the_built_in_page_shows_until_it_is_back() {
    let app = TestApp::new().await;
    save_elsewhere(&app, 0, "From the database").await;
    app.fakes.landing.down.store(true, Ordering::SeqCst);

    let down = app.get("/", None).await;
    let still_down = app.landing_cache.check().await;
    app.fakes.landing.down.store(false, Ordering::SeqCst);
    let back = app.landing_cache.check().await;
    let after = app.get("/", None).await;

    assert_eq!(down.status, StatusCode::OK);
    assert!(down.body.contains("KMP.BD in your pocket"), "built-in text");
    assert!(!still_down);
    assert!(back);
    assert!(after.body.contains("From the database"));
}

#[tokio::test]
async fn a_failed_read_keeps_the_page_already_shown() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    save_elsewhere(&app, 0, "Shown before").await;
    app.get("/", None).await;
    app.fakes.landing.down.store(true, Ordering::SeqCst);

    // Any admin change asks for a new page; reading it fails.
    app.post_form("/admin/landing/move", "move=0-down", Some(&cookie), true)
        .await;
    let page = app.get("/", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Shown before"));
}

#[tokio::test]
async fn the_server_renders_the_page_before_the_first_visitor_without_counting_it() {
    let app = TestApp::new().await;

    app_web::landing_cache::warm(&app.router, &[]).await;
    let reads_after_warm = app.fakes.landing.reads.load(Ordering::SeqCst);
    app.send(
        Request::builder()
            .uri("http://localhost/")
            .header(header::HOST, "localhost")
            .header(header::USER_AGENT, "Mozilla/5.0 (iPhone) Safari/604.1")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    app.web_analytics.save_counted().await.unwrap();
    let counted = app.fakes.web_analytics.rows();

    assert_eq!(reads_after_warm, 1);
    assert_eq!(app.fakes.landing.reads.load(Ordering::SeqCst), 1);
    assert!(
        counted.contains(&"view / 1".to_owned()),
        "the visitor only: {counted:?}"
    );
}
