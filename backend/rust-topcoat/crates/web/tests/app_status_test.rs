mod common;

use common::TestApp;
use http::StatusCode;

const POLICY_FORM: &str = "platform=android&latest_version=1.2.0&latest_build=15&min_supported_build=10\
&store_url=https%3A%2F%2Fplay.google.com%2Fstore&soft_update_enabled=true&remind_after_hours=24&message=";

#[tokio::test]
async fn api_reports_no_update_and_no_maintenance_by_default() {
    let app = TestApp::new().await;

    let response = app
        .get("/api/v1/app/status?platform=android&build=1", None)
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header("cache-control"), Some("public, max-age=30"));
    let body = response.json();
    assert_eq!(body["error"], serde_json::Value::Null);
    assert_eq!(body["data"]["update"]["type"], "none");
    assert_eq!(body["data"]["maintenance"], serde_json::Value::Null);
    assert!(body["data"]["serverTime"].as_str().unwrap().ends_with('Z'));
}

#[tokio::test]
async fn unknown_platform_is_a_validation_error_in_the_envelope() {
    let app = TestApp::new().await;

    let response = app
        .get("/api/v1/app/status?platform=symbian&build=1", None)
        .await;

    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = response.json();
    assert_eq!(body["data"], serde_json::Value::Null);
    assert_eq!(body["error"]["code"], "validation_error");
    assert!(body["error"]["fields"]["platform"].is_array());
}

#[tokio::test]
async fn admin_policy_and_maintenance_reach_the_api() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let saved = app
        .post_form(
            "/admin/app-status/release-policy",
            POLICY_FORM,
            Some(&cookie),
            true,
        )
        .await;
    assert_eq!(saved.status, StatusCode::OK);
    assert!(saved.body.contains("Saved."));

    let maintenance = app
        .post_form(
            "/admin/app-status/maintenance",
            "enabled=true&message=Back+soon",
            Some(&cookie),
            true,
        )
        .await;
    assert!(maintenance.body.contains("Maintenance is ON"));

    let body = app
        .get("/api/v1/app/status?platform=android&build=9", None)
        .await
        .json();
    assert_eq!(body["data"]["update"]["type"], "force");
    assert_eq!(body["data"]["update"]["latestBuild"], 15);
    assert_eq!(body["data"]["maintenance"]["phase"], "active");
    assert_eq!(body["data"]["maintenance"]["message"], "Back soon");
}

#[tokio::test]
async fn invalid_policy_shows_field_errors_in_the_form() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let form = POLICY_FORM
        .replace("min_supported_build=10", "min_supported_build=99")
        .replace("latest_build=15", "latest_build=abc");

    let response = app
        .post_form(
            "/admin/app-status/release-policy",
            &form,
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Enter a whole number."));
    assert!(!response.body.contains("Saved."));
}

#[tokio::test]
async fn app_status_page_renders_a_form_per_platform() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin/app-status", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    for platform in ["Android", "iOS", "Desktop", "Web"] {
        assert!(response.body.contains(platform), "missing {platform}");
    }
}
