//! `POST /api/v1/devices` (the app checks in) and `/admin/devices`.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

fn check_in(installation: Uuid, token: Option<&str>) -> Value {
    json!({
        "installationId": installation,
        "platform": "android",
        "appVersion": "1.2.0",
        "build": 12,
        "osVersion": "15",
        "model": "Pixel 9",
        "locale": "bn-BD",
        "pushToken": token,
    })
}

async fn access_token(app: &TestApp, email: &str) -> String {
    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": email, "password": "app password 1"})),
            None,
        )
        .await;
    response.json()["data"]["accessToken"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn the_app_checks_in_signed_out_then_signed_in() {
    let app = TestApp::new().await;
    let installation = Uuid::now_v7();
    let token = access_token(&app, "ada@example.com").await;

    let anonymous = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&check_in(installation, None)),
            None,
        )
        .await;
    let signed_in = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&check_in(installation, Some("fcm-1"))),
            Some(&token),
        )
        .await;

    assert_eq!(anonymous.status, StatusCode::OK, "{}", anonymous.body);
    assert_eq!(anonymous.json()["data"]["signedIn"], false);
    assert_eq!(signed_in.json()["data"]["signedIn"], true);
    assert_eq!(signed_in.json()["data"]["pushEnabled"], true);
    assert_eq!(
        anonymous.json()["data"]["id"],
        signed_in.json()["data"]["id"],
        "one install, one device"
    );
}

#[tokio::test]
async fn bad_check_ins_are_refused() {
    let app = TestApp::new().await;
    let mut unknown_platform = check_in(Uuid::now_v7(), None);
    unknown_platform["platform"] = json!("symbian");
    let mut no_version = check_in(Uuid::now_v7(), None);
    no_version["appVersion"] = json!(" ");

    let expired = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&check_in(Uuid::now_v7(), None)),
            Some("not-a-token"),
        )
        .await;
    let platform = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&unknown_platform),
            None,
        )
        .await;
    let version = app
        .api(Method::POST, "/api/v1/devices", Some(&no_version), None)
        .await;
    let not_json = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&json!({"build": "x"})),
            None,
        )
        .await;

    assert_eq!(
        expired.status,
        StatusCode::UNAUTHORIZED,
        "refresh, then check in again"
    );
    assert!(platform.json()["error"]["fields"]["platform"].is_array());
    assert!(version.json()["error"]["fields"]["appVersion"].is_array());
    assert_eq!(not_json.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admins_see_devices_with_their_users() {
    let app = TestApp::new().await;
    let token = access_token(&app, "ada@example.com").await;
    app.api(
        Method::POST,
        "/api/v1/devices",
        Some(&check_in(Uuid::now_v7(), Some("fcm-1"))),
        Some(&token),
    )
    .await;
    let mut iphone = check_in(Uuid::now_v7(), None);
    iphone["platform"] = json!("ios");
    iphone["model"] = json!("iPhone 17");
    app.api(Method::POST, "/api/v1/devices", Some(&iphone), None)
        .await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/devices", Some(&cookie)).await;
    let ios = app
        .htmx_get("/admin/devices/rows?platform=ios", Some(&cookie))
        .await;
    let search = app
        .htmx_get("/admin/devices/rows?q=ada%40", Some(&cookie))
        .await;

    assert_eq!(page.status, StatusCode::OK);
    for text in [
        "Pixel 9",
        "iPhone 17",
        "ada@example.com",
        "Signed out",
        "Push on",
        "2 installs",
        "1 can get pushes",
    ] {
        assert!(page.body.contains(text), "missing {text:?}");
    }
    assert!(ios.body.contains("iPhone 17"));
    assert!(!ios.body.contains("Pixel 9"));
    assert!(search.body.contains("Pixel 9"));
    assert!(!search.body.contains("iPhone 17"));
}

#[tokio::test]
async fn a_users_page_lists_their_devices() {
    let app = TestApp::new().await;
    let token = access_token(&app, "ada@example.com").await;
    app.api(
        Method::POST,
        "/api/v1/devices",
        Some(&check_in(Uuid::now_v7(), None)),
        Some(&token),
    )
    .await;
    let me = app.api(Method::GET, "/api/v1/me", None, Some(&token)).await;
    let user_id = me.json()["data"]["id"].as_str().unwrap().to_owned();
    let cookie = app.sign_in().await;

    let page = app
        .get(&format!("/admin/users/{user_id}"), Some(&cookie))
        .await;

    assert!(page.body.contains("Devices"));
    assert!(page.body.contains("Android · 1.2.0 (12)"));
}

#[tokio::test]
async fn devices_need_their_permission() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("users@example.com", &["users.view"])
        .await;
    let users_only = app.sign_in_as("users@example.com").await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;

    let refused = app.get("/admin/devices", Some(&users_only)).await;
    let dashboard = app.get("/admin", Some(&users_only)).await;
    let allowed = app.get("/admin/devices", Some(&viewer)).await;

    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(
        !dashboard.body.contains(r#"href="/admin/devices""#),
        "no link"
    );
    assert_eq!(allowed.status, StatusCode::OK, "viewers can look");
}

/// The `action` of the first mark form on a devices page.
fn mark_url(body: &str) -> String {
    let at = body.find("Mark as test device").expect("a mark button");
    let form = body[..at].rfind("<form").unwrap();
    let action = body[form..].find("action=\"").unwrap() + form + 8;
    let end = body[action..].find('"').unwrap() + action;
    body[action..end].to_owned()
}

#[tokio::test]
async fn test_builds_say_so_and_admins_mark_test_phones() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let mut uat = check_in(Uuid::now_v7(), Some("uat-token"));
    uat["testBuild"] = json!(true);
    let uat = app
        .api(Method::POST, "/api/v1/devices", Some(&uat), None)
        .await;
    let release = app
        .api(
            Method::POST,
            "/api/v1/devices",
            Some(&check_in(Uuid::now_v7(), Some("qa-token"))),
            None,
        )
        .await;
    let qa_phone = release.json()["data"]["id"].as_str().unwrap().to_owned();

    let page = app.get("/admin/devices", Some(&cookie)).await;
    let url = mark_url(&page.body);
    let viewer_page = app.get("/admin/devices", Some(&viewer)).await;
    let refused = app
        .post_form(
            &url,
            &format!("device={qa_phone}&marked=true"),
            Some(&viewer),
            true,
        )
        .await;
    let marked = app
        .post_form(
            &url,
            &format!("device={qa_phone}&marked=true"),
            Some(&cookie),
            true,
        )
        .await;
    let tests = app
        .htmx_get("/admin/devices/rows?test=1", Some(&cookie))
        .await;
    let audit = app.get("/admin/audit-logs", Some(&cookie)).await;

    assert_eq!(uat.json()["data"]["testDevice"], json!(true));
    assert_eq!(release.json()["data"]["testDevice"], json!(false));
    assert!(page.body.contains("Test build"), "{}", page.body);
    assert!(page.body.contains("1 test devices"));
    assert!(!viewer_page.body.contains("Mark as test device"));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert!(marked.body.contains("Test device"), "{}", marked.body);
    assert!(marked.body.contains("Unmark test device"));
    assert_eq!(tests.body.matches("<tr id=\"device-").count(), 2);
    assert!(audit.body.contains("Marked a test device"));
}
