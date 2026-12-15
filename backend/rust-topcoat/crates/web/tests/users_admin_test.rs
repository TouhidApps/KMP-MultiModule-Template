//! The user page's account details, sign-in history, sign out everywhere,
//! and the CSV export (roadmap 1.4).

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode, header};
use serde_json::json;
use topcoat::router::Body;

/// Registers an app user through the API, as the KMP app does, with a
/// `User-Agent`. Returns `(user id, access token)`.
async fn app_user(app: &TestApp, email: &str, agent: &str) -> (String, String) {
    let body = json!({"email": email, "password": "app password 1", "name": "Ada"});
    let response = app
        .send(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::USER_AGENT, agent)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    let data = response.json()["data"].clone();
    (
        data["user"]["id"].as_str().unwrap().to_owned(),
        data["accessToken"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn the_user_page_shows_how_and_when_they_sign_in() {
    let app = TestApp::new().await;
    let (id, _) = app_user(&app, "ada@example.com", "KMP/1.2.0 (Android 15; Pixel 9)").await;
    let cookie = app.sign_in().await;

    let page = app.get(&format!("/admin/users/{id}"), Some(&cookie)).await;

    assert_eq!(page.status, StatusCode::OK);
    for text in [
        "Last sign-in",
        "Signs in with",
        "Password, Emailed code",
        "Signed in on 1 device.",
        "Sign out everywhere",
        "Sign-in history",
        "Created the account",
        "KMP/1.2.0 (Android 15; Pixel 9)",
    ] {
        assert!(page.body.contains(text), "missing {text}");
    }
}

#[tokio::test]
async fn signing_out_everywhere_ends_every_app_sign_in() {
    let app = TestApp::new().await;
    let (id, token) = app_user(&app, "ada@example.com", "KMP").await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            &format!("/admin/users/{id}/sign-out-everywhere"),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let me = app.api(Method::GET, "/api/v1/me", None, Some(&token)).await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Signed out on every device."));
    assert!(response.body.contains("Not signed in anywhere."));
    assert!(!response.body.contains("<html"), "a fragment, not a page");
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn viewers_cannot_sign_users_out_or_export() {
    let app = TestApp::new().await;
    let (id, _) = app_user(&app, "ada@example.com", "KMP").await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get(&format!("/admin/users/{id}"), Some(&cookie)).await;
    let list = app.get("/admin/users", Some(&cookie)).await;
    let sign_out = app
        .post_form(
            &format!("/admin/users/{id}/sign-out-everywhere"),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let export = app.get("/admin/users/export", Some(&cookie)).await;

    assert!(!page.body.contains("Sign out everywhere"));
    assert!(!list.body.contains("Export CSV"));
    assert_eq!(sign_out.status, StatusCode::FORBIDDEN);
    assert_eq!(export.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn export_downloads_the_filtered_list_as_csv_and_is_audited() {
    let app = TestApp::new().await;
    app.fakes
        .add_user("ada@example.com", Some("=cmd|' /C calc'!A0"));
    app.fakes
        .add_user("grace@example.com", Some("Grace, Admiral"));
    let cookie = app.sign_in().await;

    let all = app.get("/admin/users/export", Some(&cookie)).await;
    let grace = app
        .get("/admin/users/export?q=grace&status=active", Some(&cookie))
        .await;
    let log = app.get("/admin/audit-logs", Some(&cookie)).await;

    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(all.header("content-type"), Some("text/csv; charset=utf-8"));
    assert!(
        all.header("content-disposition")
            .unwrap()
            .starts_with("attachment; filename=\"users-")
    );
    assert_eq!(all.header("cache-control"), Some("no-store"));
    let lines: Vec<&str> = all.body.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines[0], "id,email,name,status,joined_at,last_sign_in_at");
    assert_eq!(lines.len(), 3);
    assert!(
        all.body.contains(",'=cmd|' /C calc'!A0,"),
        "formulas are kept as text"
    );
    assert!(grace.body.contains("\"Grace, Admiral\""));
    assert!(!grace.body.contains("ada@example.com"));
    assert!(log.body.contains("Exported users"));
}

#[tokio::test]
async fn the_export_link_follows_the_live_search() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/users?q=ada", Some(&cookie)).await;
    let rows = app
        .htmx_get("/admin/users/rows?q=grace&status=suspended", Some(&cookie))
        .await;

    assert!(page.body.contains(r#"href="/admin/users/export?q=ada""#));
    assert!(!page.body.contains("hx-swap-oob"));
    assert!(rows.body.contains(r#"hx-swap-oob="true""#));
    assert!(
        rows.body
            .contains(r#"href="/admin/users/export?q=grace&amp;status=suspended""#)
    );
}

#[tokio::test]
async fn the_list_shows_the_last_sign_in() {
    let app = TestApp::new().await;
    app_user(&app, "ada@example.com", "KMP").await;
    app.fakes.add_user("never@example.com", None);
    let cookie = app.sign_in().await;

    let page = app.get("/admin/users", Some(&cookie)).await;

    assert!(page.body.contains("Last sign-in"));
    assert!(page.body.contains("Never"));
}
