//! `GET /api/v1/app/config` through the real router.

mod common;

use common::TestApp;
use http::{Request, StatusCode};
use serde_json::Value;
use topcoat::router::Body;

const ANDROID: &str = "/api/v1/app/config?platform=android&build=20";

#[tokio::test]
async fn one_call_returns_public_settings_switches_and_status() {
    let app = TestApp::new().await;

    let response = app.get(ANDROID, None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.header("cache-control"),
        Some("private, max-age=30")
    );
    assert!(response.header("etag").unwrap().starts_with('"'));
    let data = &response.json()["data"];
    assert_eq!(data["settings"]["settings.default_language"], "en");
    assert_eq!(data["settings"]["settings.show_disclaimer"], false);
    assert!(data["settings"]["settings.about_text"].is_object());
    assert_eq!(data["features"]["users.sign_up"], true);
    assert_eq!(data["status"]["update"]["type"], "none");
    assert_eq!(data["status"]["maintenance"], Value::Null);
    assert_eq!(data["status"].get("serverTime"), None, "once, at the top");
    assert!(data["serverTime"].as_str().unwrap().ends_with('Z'));
}

#[tokio::test]
async fn only_public_settings_are_sent() {
    let app = TestApp::new().await;

    let response = app.get(ANDROID, None).await;

    let settings = response.json()["data"]["settings"].clone();
    let catalog = app_domain::registry::settings_catalog();
    for def in catalog.defs() {
        assert_eq!(
            settings.get(def.key).is_some(),
            def.public,
            "`{}` public = {}",
            def.key,
            def.public
        );
    }
}

#[tokio::test]
async fn admin_changes_show_up_and_change_the_etag() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let before = app.get(ANDROID, None).await;

    app.post_form(
        "/admin/settings/save",
        "_module=settings&settings.company_name=Acme+Ltd&settings.about_text[en]=Hello&settings.about_text[bn]=%E0%A6%B9%E0%A7%8D%E0%A6%AF%E0%A6%BE%E0%A6%B2%E0%A7%8B",
        Some(&cookie),
        true,
    )
    .await;
    app.post_form(
        "/admin/features/save",
        "key=users.sign_up&platform_ios=true&rollout_percent=100",
        Some(&cookie),
        true,
    )
    .await;
    app.post_form(
        "/admin/app-status/maintenance",
        "enabled=true&message=Back+soon",
        Some(&cookie),
        true,
    )
    .await;
    let after = app.get(ANDROID, None).await;

    let data = &after.json()["data"];
    assert_eq!(data["settings"]["settings.company_name"], "Acme Ltd");
    assert_eq!(data["settings"]["settings.about_text"]["en"], "Hello");
    assert_eq!(data["settings"]["settings.about_text"]["bn"], "হ্যালো");
    assert_eq!(data["features"]["users.sign_up"], false);
    assert_eq!(data["status"]["maintenance"]["message"], "Back soon");
    assert_ne!(before.header("etag"), after.header("etag"));
}

#[tokio::test]
async fn switches_follow_platform_build_and_install() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.post_form(
        "/admin/features/save",
        "key=users.sign_up&enabled=true&platform_ios=true&min_build=30&rollout_percent=100",
        Some(&cookie),
        true,
    )
    .await;
    let on = |uri: &'static str| {
        let app = &app;
        async move { app.get(uri, None).await.json()["data"]["features"]["users.sign_up"].clone() }
    };

    assert_eq!(on("/api/v1/app/config?platform=ios&build=30").await, true);
    assert_eq!(on("/api/v1/app/config?platform=ios&build=29").await, false);
    assert_eq!(
        on("/api/v1/app/config?platform=android&build=99").await,
        false
    );

    app.post_form(
        "/admin/features/save",
        "key=users.sign_up&enabled=true&platform_android=true&platform_ios=true&platform_desktop=true&platform_web=true&rollout_percent=50",
        Some(&cookie),
        true,
    )
    .await;
    assert_eq!(
        on("/api/v1/app/config?platform=web&build=1").await,
        false,
        "a partial rollout needs the install id"
    );
    let with_id = "/api/v1/app/config?platform=web&build=1&installation_id=0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    assert_eq!(on(with_id).await, on(with_id).await, "stable per install");
}

#[tokio::test]
async fn a_matching_etag_gets_304_without_a_body() {
    let app = TestApp::new().await;
    let first = app.get(ANDROID, None).await;
    let etag = first.header("etag").unwrap().to_owned();

    let again = app
        .send(
            Request::get(ANDROID)
                .header("if-none-match", format!("W/\"other\", {etag}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let stale = app
        .send(
            Request::get(ANDROID)
                .header("if-none-match", "\"stale\"")
                .body(Body::empty())
                .unwrap(),
        )
        .await;

    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, "");
    assert_eq!(again.header("etag"), Some(etag.as_str()));
    assert_eq!(stale.status, StatusCode::OK);
}

#[tokio::test]
async fn bad_platform_or_install_id_is_a_validation_error() {
    let app = TestApp::new().await;

    let platform = app
        .get("/api/v1/app/config?platform=symbian&build=1", None)
        .await;
    let install = app
        .get(
            "/api/v1/app/config?platform=ios&build=1&installation_id=nope",
            None,
        )
        .await;
    let missing = app.get("/api/v1/app/config?platform=ios", None).await;

    assert_eq!(platform.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(platform.json()["error"]["fields"]["platform"].is_array());
    assert_eq!(install.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(install.json()["error"]["fields"]["installation_id"].is_array());
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
}
