mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

#[tokio::test]
async fn user_directory_lists_users() {
    let app = TestApp::new().await;
    app.fakes.add_user("ada@example.com", Some("Ada Lovelace"));
    let cookie = app.sign_in().await;

    let response = app.get("/admin/users", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Ada Lovelace"));
    assert!(response.body.contains(r#"id="user-rows""#));
}

#[tokio::test]
async fn search_fragment_returns_only_matching_rows() {
    let app = TestApp::new().await;
    app.fakes.add_user("ada@example.com", Some("Ada Lovelace"));
    app.fakes
        .add_user("grace@example.com", Some("Grace Hopper"));
    let cookie = app.sign_in().await;

    let response = app
        .htmx_get("/admin/users/rows?q=hopper", Some(&cookie))
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Grace Hopper"));
    assert!(!response.body.contains("Ada Lovelace"));
    assert!(!response.body.contains("<html"), "a fragment, not a page");
}

#[tokio::test]
async fn long_lists_render_an_infinite_scroll_trigger() {
    let app = TestApp::new().await;
    for index in 0..30 {
        app.fakes
            .add_user(&format!("user{index}@example.com"), None);
    }
    let cookie = app.sign_in().await;

    let first = app.htmx_get("/admin/users/rows", Some(&cookie)).await;
    assert!(first.body.contains(r#"hx-trigger="revealed""#));

    let next_url = first
        .body
        .split(r#"hx-get=""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("next page URL")
        .replace("&amp;", "&");
    let second = app.htmx_get(&next_url, Some(&cookie)).await;
    assert_eq!(second.status, StatusCode::OK);
    assert!(
        !second.body.contains(r#"hx-trigger="revealed""#),
        "last page"
    );
}

#[tokio::test]
async fn admin_can_suspend_a_user() {
    let app = TestApp::new().await;
    let user = app.fakes.add_user("ada@example.com", None);
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            &format!("/admin/users/{}/suspend", user.id),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("User suspended."));
    let audit = app.get("/admin/audit-logs", Some(&cookie)).await;
    assert!(audit.body.contains("Suspended user"));
}

#[tokio::test]
async fn viewers_cannot_suspend_users() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let user = app.fakes.add_user("ada@example.com", None);
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let response = app
        .post_form(
            &format!("/admin/users/{}/suspend", user.id),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn unknown_user_is_not_found() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let unknown = app
        .get(
            "/admin/users/0190a000-0000-7000-8000-000000000000",
            Some(&cookie),
        )
        .await;
    let malformed = app.get("/admin/users/not-a-uuid", Some(&cookie)).await;

    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(malformed.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn user_detail_page_renders() {
    let app = TestApp::new().await;
    let user = app.fakes.add_user("ada@example.com", Some("Ada Lovelace"));
    let cookie = app.sign_in().await;

    let response = app
        .get(&format!("/admin/users/{}", user.id), Some(&cookie))
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Suspend user"));
    assert!(
        response.body.contains("<title>App users · KMP.BD</title>"),
        "App users stays highlighted"
    );
}
