//! The feature switches page through the real router.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};
use serde_json::json;

const ALL_PLATFORMS: &str =
    "platform_android=true&platform_ios=true&platform_desktop=true&platform_web=true";

#[tokio::test]
async fn the_page_lists_declared_switches_with_their_state() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin/features", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    for text in [
        "Feature switches",
        "New sign-ups",
        "users.sign_up",
        "Who gets it: </span>Everyone",
        "Default: on",
    ] {
        assert!(response.body.contains(text), "missing {text}");
    }
    assert!(
        response.body.contains(r#"href="/admin/features""#),
        "sidebar link"
    );
}

#[tokio::test]
async fn saving_a_targeted_rule_returns_the_card_with_a_summary() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            "/admin/features/save",
            "key=users.sign_up&enabled=true&platform_android=true&min_build=42&rollout_percent=25",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(!response.body.contains("<html"), "a fragment, not a page");
    for text in [
        "Saved.",
        "On for some",
        "Android · build 42 and newer · 25% of installs",
        r#"value="42""#,
        "changed ",
    ] {
        assert!(response.body.contains(text), "missing {text}");
    }
}

#[tokio::test]
async fn invalid_numbers_and_no_platform_keep_what_was_typed() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let numbers = app
        .post_form(
            "/admin/features/save",
            &format!(
                "key=users.sign_up&enabled=true&{ALL_PLATFORMS}&min_build=abc&rollout_percent=150"
            ),
            Some(&cookie),
            true,
        )
        .await;
    let no_platform = app
        .post_form(
            "/admin/features/save",
            "key=users.sign_up&enabled=true&rollout_percent=100",
            Some(&cookie),
            true,
        )
        .await;

    assert!(numbers.body.contains("Enter a whole number."));
    assert!(numbers.body.contains(r#"value="abc""#));
    assert!(no_platform.body.contains("Choose at least one platform"));
    let snapshot = app.fakes.shared_feature_service().snapshot().await.unwrap();
    assert!(
        !snapshot.state("users.sign_up").unwrap().rule.is_targeted(),
        "nothing saved"
    );
}

#[tokio::test]
async fn viewers_see_switches_but_cannot_change_them() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/features", Some(&cookie)).await;
    let save = app
        .post_form(
            "/admin/features/save",
            "key=users.sign_up",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("disabled"));
    assert_eq!(save.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_unknown_switch_is_not_found() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            "/admin/features/save",
            "key=users.nope",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn turning_off_sign_ups_closes_registration_in_the_api_at_once() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.post_form(
        "/admin/features/save",
        &format!("key=users.sign_up&{ALL_PLATFORMS}&rollout_percent=100"),
        Some(&cookie),
        true,
    )
    .await;

    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": "new@example.com", "password": "app password 1"})),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(response.json()["error"]["code"], "sign_up_closed");
}
