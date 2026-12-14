//! `/api/v1/auth/*` and `/api/v1/me`: the KMP app signs in through this
//! backend with JSON and bearer tokens.

mod common;

use common::TestApp;
use http::{Method, StatusCode};
use serde_json::{Value, json};

async fn register(app: &TestApp, email: &str) -> Value {
    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": email, "password": "app password 1", "name": "Ada"})),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    response.json()["data"].clone()
}

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

#[tokio::test]
async fn people_register_and_use_their_access_token() {
    let app = TestApp::new().await;

    let tokens = register(&app, "Ada@Example.com").await;
    let me = app
        .api(
            Method::GET,
            "/api/v1/me",
            None,
            Some(text(&tokens, "/accessToken")),
        )
        .await;
    let anonymous = app.api(Method::GET, "/api/v1/me", None, None).await;
    let bad_token = app.api(Method::GET, "/api/v1/me", None, Some("nope")).await;

    assert_eq!(text(&tokens, "/tokenType"), "Bearer");
    assert_eq!(tokens["expiresIn"], 900);
    assert_eq!(text(&tokens, "/user/email"), "ada@example.com");
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.header("cache-control"), Some("no-store"));
    assert_eq!(text(&me.json(), "/data/name"), "Ada");
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        text(&anonymous.json(), "/error/code"),
        "invalid_access_token"
    );
    assert_eq!(bad_token.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn registration_errors_name_the_field() {
    let app = TestApp::new().await;
    register(&app, "ada@example.com").await;

    let duplicate = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": "ada@example.com", "password": "app password 1"})),
            None,
        )
        .await;
    let short = app
        .api(
            Method::POST,
            "/api/v1/auth/register",
            Some(&json!({"email": "new@example.com", "password": "short"})),
            None,
        )
        .await;
    let not_json = app
        .api(Method::POST, "/api/v1/auth/register", None, None)
        .await;

    assert_eq!(duplicate.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(duplicate.json()["error"]["fields"]["email"].is_array());
    assert!(short.json()["error"]["fields"]["password"].is_array());
    assert_eq!(not_json.status, StatusCode::BAD_REQUEST);
    assert_eq!(text(&not_json.json(), "/error/code"), "bad_request");
}

#[tokio::test]
async fn signing_in_with_a_password() {
    let app = TestApp::new().await;
    register(&app, "ada@example.com").await;

    let ok = app
        .api(
            Method::POST,
            "/api/v1/auth/sign-in",
            Some(&json!({"email": "ada@example.com", "password": "app password 1"})),
            None,
        )
        .await;
    let wrong = app
        .api(
            Method::POST,
            "/api/v1/auth/sign-in",
            Some(&json!({"email": "ada@example.com", "password": "nope"})),
            None,
        )
        .await;

    assert_eq!(ok.status, StatusCode::OK);
    assert_ne!(text(&ok.json(), "/data/refreshToken"), "");
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(text(&wrong.json(), "/error/code"), "invalid_credentials");
}

#[tokio::test]
async fn signing_in_with_an_emailed_code_creates_the_account() {
    let app = TestApp::new().await;

    let sent = app
        .api(
            Method::POST,
            "/api/v1/auth/code",
            Some(&json!({"email": "new@example.com"})),
            None,
        )
        .await;
    let code = app.fakes.mailer.last_code().unwrap();
    let wrong = app
        .api(
            Method::POST,
            "/api/v1/auth/verify-code",
            Some(&json!({"email": "new@example.com", "code": "000000"})),
            None,
        )
        .await;
    let ok = app
        .api(
            Method::POST,
            "/api/v1/auth/verify-code",
            Some(&json!({"email": "new@example.com", "code": code})),
            None,
        )
        .await;

    assert_eq!(sent.json()["data"]["sent"], true);
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(text(&wrong.json(), "/error/code"), "invalid_code");
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(text(&ok.json(), "/data/user/email"), "new@example.com");
}

#[tokio::test]
async fn refresh_tokens_rotate_and_a_reused_one_ends_the_sign_in() {
    let app = TestApp::new().await;
    let first = register(&app, "ada@example.com").await;
    let refresh = |token: String| {
        let app = &app;
        async move {
            app.api(
                Method::POST,
                "/api/v1/auth/refresh",
                Some(&json!({"refreshToken": token})),
                None,
            )
            .await
        }
    };

    let second = refresh(text(&first, "/refreshToken").to_owned()).await;
    let replay = refresh(text(&first, "/refreshToken").to_owned()).await;
    let after = refresh(text(&second.json(), "/data/refreshToken").to_owned()).await;

    assert_eq!(second.status, StatusCode::OK);
    assert_eq!(replay.status, StatusCode::UNAUTHORIZED);
    assert_eq!(text(&replay.json(), "/error/code"), "invalid_refresh_token");
    assert_eq!(
        after.status,
        StatusCode::UNAUTHORIZED,
        "the whole sign-in ended"
    );
}

#[tokio::test]
async fn signing_out_ends_the_access_token() {
    let app = TestApp::new().await;
    let tokens = register(&app, "ada@example.com").await;
    let access = text(&tokens, "/accessToken");

    let out = app
        .api(Method::POST, "/api/v1/auth/sign-out", None, Some(access))
        .await;
    let me = app.api(Method::GET, "/api/v1/me", None, Some(access)).await;
    let again = app
        .api(Method::POST, "/api/v1/auth/sign-out", None, None)
        .await;

    assert_eq!(out.json()["data"]["signedOut"], true);
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(again.status, StatusCode::OK, "signing out never fails");
}

#[tokio::test]
async fn people_delete_their_account_from_the_app() {
    let app = TestApp::new().await;
    let tokens = register(&app, "ada@example.com").await;
    let access = text(&tokens, "/accessToken");

    let wrong = app
        .api(
            Method::POST,
            "/api/v1/me/delete",
            Some(&json!({"password": "nope"})),
            Some(access),
        )
        .await;
    let deleted = app
        .api(
            Method::POST,
            "/api/v1/me/delete",
            Some(&json!({"password": "app password 1"})),
            Some(access),
        )
        .await;
    let me = app.api(Method::GET, "/api/v1/me", None, Some(access)).await;
    let sign_in = app
        .api(
            Method::POST,
            "/api/v1/auth/sign-in",
            Some(&json!({"email": "ada@example.com", "password": "app password 1"})),
            None,
        )
        .await;

    assert_eq!(wrong.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(deleted.json()["data"]["deleted"], true);
    assert_eq!(me.status, StatusCode::UNAUTHORIZED);
    assert_eq!(sign_in.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn code_only_accounts_confirm_deletion_with_an_emailed_code() {
    let app = TestApp::new().await;
    app.api(
        Method::POST,
        "/api/v1/auth/code",
        Some(&json!({"email": "new@example.com"})),
        None,
    )
    .await;
    let code = app.fakes.mailer.last_code().unwrap();
    let tokens = app
        .api(
            Method::POST,
            "/api/v1/auth/verify-code",
            Some(&json!({"email": "new@example.com", "code": code})),
            None,
        )
        .await
        .json();
    let access = text(&tokens, "/data/accessToken");

    app.api(Method::POST, "/api/v1/me/delete-code", None, Some(access))
        .await;
    let delete_code = app.fakes.mailer.last_code().unwrap();
    let deleted = app
        .api(
            Method::POST,
            "/api/v1/me/delete",
            Some(&json!({"code": delete_code})),
            Some(access),
        )
        .await;

    assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
}

#[tokio::test]
async fn suspended_users_are_told_after_the_right_password() {
    use app_domain::users::{UserRepository, UserStatus};
    use uuid::Uuid;

    let app = TestApp::new().await;
    let tokens = register(&app, "ada@example.com").await;
    let id: Uuid = text(&tokens, "/user/id").parse().unwrap();
    app.fakes
        .users
        .set_status(id, UserStatus::Suspended)
        .await
        .unwrap();

    let response = app
        .api(
            Method::POST,
            "/api/v1/auth/sign-in",
            Some(&json!({"email": "ada@example.com", "password": "app password 1"})),
            None,
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert_eq!(text(&response.json(), "/error/code"), "account_suspended");
}

#[tokio::test]
async fn google_and_apple_id_tokens_sign_in() {
    use app_domain::{testing::FakeIdTokens, users::account::IdentityProvider};

    let app = TestApp::new().await;
    let google = FakeIdTokens::token(IdentityProvider::Google, "g-1", "ada@example.com", true);
    let apple = FakeIdTokens::token(IdentityProvider::Apple, "a-1", "ada@example.com", true);

    let first = app
        .api(
            Method::POST,
            "/api/v1/auth/google",
            Some(&json!({"idToken": google})),
            None,
        )
        .await;
    let linked = app
        .api(
            Method::POST,
            "/api/v1/auth/apple",
            Some(&json!({"idToken": apple, "name": "Ada"})),
            None,
        )
        .await;
    let forged = app
        .api(
            Method::POST,
            "/api/v1/auth/google",
            Some(&json!({"idToken": "forged"})),
            None,
        )
        .await;

    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(
        text(&first.json(), "/data/user/id"),
        text(&linked.json(), "/data/user/id"),
        "one person, two providers, one account"
    );
    assert_eq!(forged.status, StatusCode::UNAUTHORIZED);
    assert_eq!(text(&forged.json(), "/error/code"), "invalid_id_token");
}
