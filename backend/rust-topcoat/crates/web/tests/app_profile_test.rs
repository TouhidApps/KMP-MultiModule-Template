//! `/api/v1/me/*`: the signed-in app user changes their name, photo,
//! password and email. Docs: `docs/features/app-profile.md`.

mod common;

use common::TestApp;
use http::{Method, StatusCode};
use serde_json::{Value, json};

const PASSWORD: &str = "app password 1";

async fn register(app: &TestApp, email: &str) -> String {
    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": email, "password": PASSWORD})),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    text(&response.json(), "/data/accessToken").to_owned()
}

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(512_u32.to_be_bytes());
    bytes.extend(512_u32.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

#[tokio::test]
async fn me_shows_how_the_account_signs_in() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;

    let me = app.api(Method::GET, "/api/v1/me", None, Some(&token)).await;

    assert_eq!(me.json()["data"]["hasPassword"], true);
    assert_eq!(me.json()["data"]["photoUrl"], Value::Null);
}

#[tokio::test]
async fn the_name_changes() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;

    let named = app
        .api(
            Method::POST,
            "/api/v1/me/profile",
            Some(&json!({"name": " Ada "})),
            Some(&token),
        )
        .await;
    let too_long = app
        .api(
            Method::POST,
            "/api/v1/me/profile",
            Some(&json!({"name": "x".repeat(101)})),
            Some(&token),
        )
        .await;
    let anonymous = app
        .api(
            Method::POST,
            "/api/v1/me/profile",
            Some(&json!({"name": "Ada"})),
            None,
        )
        .await;

    assert_eq!(named.status, StatusCode::OK, "{}", named.body);
    assert_eq!(named.header("cache-control"), Some("no-store"));
    assert_eq!(text(&named.json(), "/data/name"), "Ada");
    assert_eq!(too_long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(too_long.json()["error"]["fields"]["name"].is_array());
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_photo_is_uploaded_shown_and_removed() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;
    let bearer = format!("Bearer {token}");
    let auth = [("authorization", bearer.as_str())];

    let uploaded = app
        .api_multipart_file("/api/v1/me/photo", &[], Some(("photo", &png())), &auth)
        .await;
    let not_image = app
        .api_multipart_file(
            "/api/v1/me/photo",
            &[],
            Some(("photo", b"not a picture")),
            &auth,
        )
        .await;
    let missing = app
        .api_multipart_file("/api/v1/me/photo", &[], None, &auth)
        .await;

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    let url = text(&uploaded.json(), "/data/photoUrl").to_owned();
    assert!(
        url.starts_with("http") && url.contains("/files/public/"),
        "{url}"
    );
    let path = &url[url.find("/files/").unwrap()..];
    assert_eq!(app.get(path, None).await.status, StatusCode::OK);
    assert_eq!(not_image.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(not_image.json()["error"]["fields"]["photo"].is_array());
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);

    let removed = app
        .api(Method::POST, "/api/v1/me/remove-photo", None, Some(&token))
        .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    assert_eq!(removed.json()["data"]["photoUrl"], Value::Null);
    assert_eq!(app.get(path, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_password_changes_and_other_devices_sign_out() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;
    let other = app
        .api(
            Method::POST,
            "/api/v1/auth/sign-in",
            Some(&json!({"email": "ada@example.com", "password": PASSWORD})),
            None,
        )
        .await;
    let other_token = text(&other.json(), "/data/accessToken").to_owned();

    let wrong = app
        .api(
            Method::POST,
            "/api/v1/me/password",
            Some(&json!({"currentPassword": "nope", "newPassword": "new password 2"})),
            Some(&token),
        )
        .await;
    let changed = app
        .api(
            Method::POST,
            "/api/v1/me/password",
            Some(&json!({"currentPassword": PASSWORD, "newPassword": "new password 2"})),
            Some(&token),
        )
        .await;

    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(wrong.json()["error"]["fields"]["currentPassword"].is_array());
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    assert_eq!(changed.json()["data"]["changed"], true);
    assert_eq!(
        app.api(Method::GET, "/api/v1/me", None, Some(&token))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        app.api(Method::GET, "/api/v1/me", None, Some(&other_token))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn the_email_changes_with_a_code_sent_to_the_new_address() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;
    register(&app, "in_use@example.com").await;

    let in_use = app
        .api(
            Method::POST,
            "/api/v1/me/email-code",
            Some(&json!({"email": "in_use@example.com"})),
            Some(&token),
        )
        .await;
    let sent = app
        .api(
            Method::POST,
            "/api/v1/me/email-code",
            Some(&json!({"email": "new@example.com"})),
            Some(&token),
        )
        .await;
    let code = app.fakes.mailer.last_code().unwrap();
    let wrong = app
        .api(
            Method::POST,
            "/api/v1/me/email",
            Some(&json!({"email": "new@example.com", "code": "000000"})),
            Some(&token),
        )
        .await;
    let moved = app
        .api(
            Method::POST,
            "/api/v1/me/email",
            Some(&json!({"email": "new@example.com", "code": code})),
            Some(&token),
        )
        .await;

    assert_eq!(in_use.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(in_use.json()["error"]["fields"]["email"].is_array());
    assert_eq!(sent.json()["data"]["sent"], true);
    assert!(wrong.json()["error"]["fields"]["code"].is_array());
    assert_eq!(moved.status, StatusCode::OK, "{}", moved.body);
    assert_eq!(text(&moved.json(), "/data/email"), "new@example.com");
}

#[tokio::test]
async fn deleting_the_account_deletes_its_photo() {
    let app = TestApp::new().await;
    let token = register(&app, "ada@example.com").await;
    let bearer = format!("Bearer {token}");
    let uploaded = app
        .api_multipart_file(
            "/api/v1/me/photo",
            &[],
            Some(("photo", &png())),
            &[("authorization", &bearer)],
        )
        .await;
    let url = text(&uploaded.json(), "/data/photoUrl").to_owned();
    let path = &url[url.find("/files/").unwrap()..];

    let deleted = app
        .api(
            Method::POST,
            "/api/v1/me/delete",
            Some(&json!({"password": PASSWORD})),
            Some(&token),
        )
        .await;

    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
    assert_eq!(app.get(path, None).await.status, StatusCode::NOT_FOUND);
}
