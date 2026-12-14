mod common;

use common::{ADMIN_EMAIL, TestApp};
use http::StatusCode;

#[tokio::test]
async fn signed_out_visitors_are_sent_to_sign_in() {
    let app = TestApp::new().await;

    let response = app.get("/admin", None).await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header("location"), Some("/auth/login"));
}

#[tokio::test]
async fn htmx_requests_get_a_full_page_redirect() {
    let app = TestApp::new().await;

    let response = app.htmx_get("/admin/users/rows", None).await;

    assert_eq!(response.header("hx-redirect"), Some("/auth/login"));
}

#[tokio::test]
async fn login_page_renders_and_is_not_indexed() {
    let app = TestApp::new().await;

    let response = app.get("/auth/login", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Sign in"));
    assert!(
        response
            .body
            .contains(r#"name="robots" content="noindex, nofollow""#)
    );
}

#[tokio::test]
async fn wrong_password_with_htmx_returns_the_form_with_an_error() {
    let app = TestApp::new().await;
    let form = "email=owner%40example.com&password=wrong";

    let response = app.post_form("/auth/login", form, None, true).await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Email or password is incorrect."));
    assert!(
        !response.body.contains("<html"),
        "only the form fragment is returned"
    );
    assert!(response.session_cookie().is_none());
}

#[tokio::test]
async fn wrong_password_without_htmx_redirects_back_with_a_flag() {
    let app = TestApp::new().await;

    let response = app
        .post_form(
            "/auth/login",
            "email=owner%40example.com&password=wrong",
            None,
            false,
        )
        .await;

    assert_eq!(response.status, StatusCode::SEE_OTHER);
    assert_eq!(response.header("location"), Some("/auth/login?failed=1"));
}

#[tokio::test]
async fn signing_in_opens_the_dashboard() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Dashboard"));
    assert!(response.body.contains(ADMIN_EMAIL));
    assert!(
        response.body.contains("Signed in"),
        "sign-in is in the audit feed"
    );
}

#[tokio::test]
async fn signing_out_ends_the_session() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form("/auth/logout", "", Some(&cookie), false)
        .await;
    assert_eq!(response.status, StatusCode::SEE_OTHER);

    let after = app.get("/admin", Some(&cookie)).await;
    assert_eq!(
        after.status,
        StatusCode::SEE_OTHER,
        "the old cookie no longer works"
    );
}
