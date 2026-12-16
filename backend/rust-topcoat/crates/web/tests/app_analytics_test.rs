//! App analytics (roadmap 5.4): the app's endpoint, the kill switch and the
//! admin page.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode};
use serde_json::json;
use topcoat::router::Body;

const PAGE: &str = "/admin/app-analytics";

async fn send(app: &TestApp, install: &str, body: serde_json::Value) -> common::TestResponse {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/app-events")
        .header("content-type", "application/json")
        .header("x-installation-id", install)
        .body(Body::from(body.to_string()))
        .unwrap();
    app.send(request).await
}

fn events(platform: &str) -> serde_json::Value {
    json!({"platform": platform, "appVersion": "1.2.0", "events": [
        {"name": "screen_view", "screen": "profile", "userEmail": "ada@example.com"},
        {"name": "ui_click", "screen": "profile", "element": "save_button"},
        {"name": "profile_saved", "params": {"fields": 2}},
        {"name": "ada@example.com"}
    ]})
}

const ADA: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";
const BOB: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e60";

#[tokio::test]
async fn viewers_see_what_the_app_sent() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;
    let empty = app.get(PAGE, Some(&cookie)).await;
    assert!(empty.body.contains("None in these days."));

    let sent = send(&app, ADA, events("android")).await;
    send(&app, BOB, events("ios")).await;
    assert_eq!(sent.status, StatusCode::ACCEPTED, "{}", sent.body);
    assert_eq!(sent.json()["data"], json!({"accepted": 3, "enabled": true}));
    assert_eq!(sent.header("cache-control"), Some("no-store"));

    let page = app.get(PAGE, Some(&cookie)).await;
    for text in [
        "profile / save_button",
        "profile_saved",
        "Android 1.2.0",
        "iOS 1.2.0",
        "Active installs per day",
        "30 days · most in a day 2",
    ] {
        assert!(page.body.contains(text), "{text}");
    }
    assert!(!page.body.contains("ada@example.com"));
    let ios = app
        .get(&format!("{PAGE}?days=7&platform=ios"), Some(&cookie))
        .await;
    assert!(ios.body.contains("7 days · most in a day 1"));
    assert!(!ios.body.contains("Android 1.2.0"));
    assert!(
        ios.body.contains("platform=ios&amp;days=90")
            || ios.body.contains("days=90&amp;platform=ios")
    );
    for query in ["days=8", "platform=fridge"] {
        let odd = app.get(&format!("{PAGE}?{query}"), Some(&cookie)).await;
        assert!(odd.status.is_client_error(), "{query}");
    }
}

#[tokio::test]
async fn odd_requests_are_refused() {
    let app = TestApp::new().await;
    for (install, body) in [
        (ADA, json!({"platform": "android", "events": "none"})),
        (ADA, json!({"platform": "fridge", "events": []})),
        ("not-an-id", events("android")),
    ] {
        let answer = send(&app, install, body).await;
        assert!(answer.status.is_client_error(), "{}", answer.body);
    }
}

#[tokio::test]
async fn the_kill_switch_reaches_the_app_in_the_answer_and_in_remote_config() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let form = "_module=app_analytics&app_analytics.keep_days=90";
    let saved = app
        .post_form("/admin/settings/save", form, Some(&cookie), true)
        .await;
    assert!(saved.status.is_success(), "{}", saved.body);

    let sent = send(&app, ADA, events("android")).await;
    let config = app
        .get("/api/v1/app/config?platform=android&build=12", None)
        .await;
    let page = app.get(PAGE, Some(&cookie)).await;

    assert_eq!(
        sent.json()["data"],
        json!({"accepted": 0, "enabled": false})
    );
    assert!(config.body.contains("app_analytics.collecting"));
    assert!(page.body.contains("Collecting is off"));
}

#[tokio::test]
async fn others_see_nothing() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    let other = app.sign_in_as("faq@example.com").await;
    let hidden = app.get(PAGE, Some(&other)).await;
    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
}
