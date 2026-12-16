//! App error monitor (roadmap 5.1): the app's endpoint, the kill switch and
//! the admin pages.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode};
use serde_json::json;
use topcoat::router::Body;

const PATH: &str = "/api/v1/app-errors";
const INSTALL: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";

async fn send(app: &TestApp, body: serde_json::Value) -> common::TestResponse {
    let request = Request::builder()
        .method(Method::POST)
        .uri(PATH)
        .header("content-type", "application/json")
        .header("x-installation-id", INSTALL)
        .body(Body::from(body.to_string()))
        .unwrap();
    app.send(request).await
}

fn crash(version: &str) -> serde_json::Value {
    json!({
        "platform": "android", "appVersion": version, "build": 12, "osVersion": "16",
        "model": "Pixel 9", "occurredAt": "2025-12-31T23:00:00Z", "fatal": true,
        "tag": "crash", "message": "No user <b>ada@example.com</b>",
        "exceptionClass": "kotlin.IllegalStateException", "screen": "profile",
        "stackTrace": "kotlin.IllegalStateException\n\tat bd.kmp.A.b(A.kt:1)"
    })
}

/// The page of the only stored error.
async fn error_url(app: &TestApp, cookie: &str) -> String {
    let list = app.get("/admin/app-errors?status=all", Some(cookie)).await;
    let start = list
        .body
        .find("/admin/app-errors/0")
        .expect("a link to the error");
    list.body[start..].split('"').next().unwrap().to_owned()
}

#[tokio::test]
async fn the_app_reports_errors_in_batches_without_an_account() {
    let app = TestApp::new().await;
    let sent = send(
        &app,
        json!({"errors": [
            crash("1.0"),
            crash("1.1"),
            {"platform": "ios", "message": "odd", "occurredAt": "yesterday", "extra": 1},
            {"platform": "fridge", "message": "skipped"}
        ]}),
    )
    .await;
    let broken = send(&app, json!({"errors": "none"})).await;

    assert_eq!(sent.status, StatusCode::ACCEPTED, "{}", sent.body);
    assert_eq!(sent.json()["data"], json!({"accepted": 3, "enabled": true}));
    assert_eq!(sent.header("cache-control"), Some("no-store"));
    assert_eq!(broken.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_kill_switch_reaches_the_app_in_the_answer_and_in_remote_config() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let form = "_module=app_errors&app_errors.alert_email=&app_errors.spike_threshold=50\
                &app_errors.keep_days=30";
    let saved = app
        .post_form("/admin/settings/save", form, Some(&cookie), true)
        .await;
    let sent = send(&app, json!({"errors": [crash("1.0")]})).await;
    let config = app
        .get("/api/v1/app/config?platform=android&build=12", None)
        .await;
    let list = app.get("/admin/app-errors", Some(&cookie)).await;

    assert!(saved.status.is_success(), "{}", saved.body);
    assert_eq!(sent.status, StatusCode::ACCEPTED);
    assert_eq!(
        sent.json()["data"],
        json!({"accepted": 0, "enabled": false})
    );
    assert!(
        config.body.contains("app_errors.reporting"),
        "{}",
        config.body
    );
    assert!(!config.body.contains("alert_email"), "{}", config.body);
    assert!(list.body.contains("Collecting is off"));
    assert!(list.body.contains("No errors here."));
}

#[tokio::test]
async fn admins_see_an_error_masked_and_escaped_and_resolve_it() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    send(&app, json!({"errors": [crash("1.0"), crash("1.1")]})).await;

    let list = app.get("/admin/app-errors", Some(&cookie)).await;
    assert!(list.body.contains("IllegalStateException"));
    assert!(
        list.body.contains("No user &lt;b&gt;***@***"),
        "{}",
        list.body
    );
    let url = error_url(&app, &cookie).await;
    let page = app.get(&url, Some(&cookie)).await;
    assert_eq!(page.status, StatusCode::OK);
    for text in [
        "Pixel 9 · Android 16 · 1.1 (12) · screen profile",
        "at bd.kmp.A.b(A.kt:1)",
        "Android 1.0",
        "Errors per day",
        "Delete error",
    ] {
        assert!(page.body.contains(text), "{text}");
    }
    assert!(!page.body.contains("ada@example.com"));

    let resolved = app
        .post_form(
            &format!("{url}/status"),
            "status=resolved",
            Some(&cookie),
            true,
        )
        .await;
    assert!(resolved.body.contains("Open again"), "{}", resolved.body);
    assert!(!resolved.body.contains("<html"));
    let open = app.htmx_get("/admin/app-errors/rows", Some(&cookie)).await;
    assert!(open.body.contains("No errors here."));
    let found = app
        .htmx_get(
            "/admin/app-errors/rows?status=all&platform=android&q=1.1",
            Some(&cookie),
        )
        .await;
    assert!(found.body.contains("IllegalStateException"));

    let deleted = app
        .post_form(&format!("{url}/delete"), "", Some(&cookie), true)
        .await;
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/app-errors"));
    let gone = app.get(&url, Some(&cookie)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn viewers_read_and_others_see_nothing() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    send(&app, json!({"errors": [crash("1.0")]})).await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let other = app.sign_in_as("faq@example.com").await;

    let url = error_url(&app, &viewer).await;
    let page = app.get(&url, Some(&viewer)).await;
    let refused = app
        .post_form(
            &format!("{url}/status"),
            "status=ignored",
            Some(&viewer),
            true,
        )
        .await;
    let hidden = app.get("/admin/app-errors", Some(&other)).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Delete error"));
    assert!(!page.body.contains(">Resolve<"));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
}
