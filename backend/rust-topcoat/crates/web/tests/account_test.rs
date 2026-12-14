//! The public account pages: branded sign-in, email-code sign-in, forgot and
//! reset password, registration, and approving new admins.

mod common;

use app_domain::{auth::AdminStatus, shared::Email};
use common::{ADMIN_EMAIL, PASSWORD, TestApp};
use http::StatusCode;

fn form_value(text: &str) -> String {
    text.replace('%', "%25")
        .replace('@', "%40")
        .replace('&', "%26")
        .replace('+', "%2B")
        .replace(' ', "+")
}

#[tokio::test]
async fn login_page_is_branded_and_links_to_every_option() {
    let app = TestApp::new().await;

    let page = app.get("/auth/login", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Welcome to KMP.BD admin panel"));
    for link in [
        "/auth/forgot-password",
        "/auth/register",
        "/auth/email-code",
    ] {
        assert!(page.body.contains(link), "missing link to {link}");
    }
}

#[tokio::test]
async fn registration_can_be_switched_off() {
    let app = TestApp::without_registration().await;

    let page = app.get("/auth/login", None).await;
    assert!(!page.body.contains("/auth/register"));
    let register = app.get("/auth/register", None).await;
    assert_eq!(register.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn email_code_signs_in_without_a_password() {
    let app = TestApp::new().await;
    assert_eq!(
        app.get("/auth/email-code", None).await.status,
        StatusCode::OK
    );

    let sent = app
        .post_form(
            "/auth/email-code/send",
            &format!("email={}", form_value(ADMIN_EMAIL)),
            None,
            true,
        )
        .await;
    assert_eq!(sent.status, StatusCode::OK);
    assert!(sent.body.contains("Enter the 6-digit code"));
    let code = app.fakes.mailer.last_code().expect("code emailed");

    let verified = app
        .post_form(
            "/auth/email-code/verify",
            &format!("email={}&code={code}", form_value(ADMIN_EMAIL)),
            None,
            false,
        )
        .await;
    assert_eq!(verified.status, StatusCode::SEE_OTHER);
    let cookie = verified.session_cookie().expect("signed in");
    assert_eq!(
        app.get("/admin", Some(&cookie)).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn unknown_email_sees_the_same_code_step() {
    let app = TestApp::new().await;

    let sent = app
        .post_form(
            "/auth/email-code/send",
            "email=ghost%40example.com",
            None,
            true,
        )
        .await;

    assert!(sent.body.contains("Enter the 6-digit code"));
    assert_eq!(app.fakes.mailer.sent(), []);
}

#[tokio::test]
async fn wrong_code_shows_an_error_in_the_form() {
    let app = TestApp::new().await;
    app.post_form(
        "/auth/email-code/send",
        &format!("email={}", form_value(ADMIN_EMAIL)),
        None,
        true,
    )
    .await;

    let response = app
        .post_form(
            "/auth/email-code/verify",
            &format!("email={}&code=000000", form_value(ADMIN_EMAIL)),
            None,
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("wrong or has expired"));
    assert!(response.session_cookie().is_none());
}

#[tokio::test]
async fn forgot_and_reset_password() {
    let app = TestApp::new().await;
    assert_eq!(
        app.get("/auth/forgot-password", None).await.status,
        StatusCode::OK
    );

    let requested = app
        .post_form(
            "/auth/forgot-password",
            &format!("email={}", form_value(ADMIN_EMAIL)),
            None,
            true,
        )
        .await;
    assert!(requested.body.contains("Check your email"));
    let token = app.fakes.mailer.last_reset_token().expect("link emailed");

    let form = app
        .get(&format!("/auth/reset-password?token={token}"), None)
        .await;
    assert_eq!(form.status, StatusCode::OK);
    assert!(form.body.contains("Choose a new password"));

    let new_password = "my new long passphrase";
    let reset = app
        .post_form(
            "/auth/reset-password",
            &format!(
                "token={token}&password={p}&password_confirmation={p}",
                p = form_value(new_password)
            ),
            None,
            false,
        )
        .await;
    assert_eq!(reset.status, StatusCode::SEE_OTHER);
    assert_eq!(
        reset.header("location"),
        Some("/auth/login?notice=password-changed")
    );

    let sign_in = app
        .post_form(
            "/auth/login",
            &format!(
                "email={}&password={}",
                form_value(ADMIN_EMAIL),
                form_value(new_password)
            ),
            None,
            false,
        )
        .await;
    assert_eq!(sign_in.status, StatusCode::SEE_OTHER);
    assert!(sign_in.session_cookie().is_some());
}

#[tokio::test]
async fn reset_page_explains_an_expired_link() {
    let app = TestApp::new().await;

    let page = app.get("/auth/reset-password?token=nope", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("expired"));
    assert!(page.body.contains("/auth/forgot-password"));
}

#[tokio::test]
async fn reset_form_shows_password_rules() {
    let app = TestApp::new().await;
    app.post_form(
        "/auth/forgot-password",
        &format!("email={}", form_value(ADMIN_EMAIL)),
        None,
        true,
    )
    .await;
    let token = app.fakes.mailer.last_reset_token().unwrap();

    let response = app
        .post_form(
            "/auth/reset-password",
            &format!("token={token}&password=short&password_confirmation=short"),
            None,
            true,
        )
        .await;

    assert!(response.body.contains("at least 12 characters"));
}

#[tokio::test]
async fn registration_waits_for_approval() {
    let app = TestApp::new().await;
    assert_eq!(app.get("/auth/register", None).await.status, StatusCode::OK);

    let registered = app
        .post_form(
            "/auth/register",
            &format!(
                "name=Ada+Lovelace&email=ada%40example.com&password={p}&password_confirmation={p}",
                p = form_value(PASSWORD)
            ),
            None,
            true,
        )
        .await;
    assert!(registered.body.contains("Request received"));

    let sign_in = app
        .post_form(
            "/auth/login",
            &format!("email=ada%40example.com&password={}", form_value(PASSWORD)),
            None,
            true,
        )
        .await;
    assert!(sign_in.body.contains("waiting for approval"));
}

#[tokio::test]
async fn registration_shows_field_errors() {
    let app = TestApp::new().await;

    let response = app
        .post_form(
            "/auth/register",
            "name=&email=nope&password=short&password_confirmation=other",
            None,
            true,
        )
        .await;

    assert!(response.body.contains("Enter your name."));
    assert!(response.body.contains("The passwords do not match."));
}

#[tokio::test]
async fn admins_approve_pending_accounts() {
    let app = TestApp::new().await;
    let pending = app
        .fakes
        .add_admin("new@example.com", AdminStatus::Pending)
        .await;
    let cookie = app.sign_in().await;

    let list = app.get("/admin/admins", Some(&cookie)).await;
    assert_eq!(list.status, StatusCode::OK);
    assert!(list.body.contains("new@example.com"));
    assert!(list.body.contains("Pending approval"));

    let approved = app
        .post_form(
            &format!("/admin/admins/{}/approve", pending.id),
            "",
            Some(&cookie),
            true,
        )
        .await;
    assert_eq!(approved.status, StatusCode::OK);
    assert!(approved.body.contains("Active"));
    let email = Email::parse("new@example.com").unwrap();
    assert_eq!(
        app.fakes.admin_by_email(&email).unwrap().status,
        AdminStatus::Active
    );
}

#[tokio::test]
async fn viewers_cannot_approve() {
    let app = TestApp::new().await;
    let pending = app
        .fakes
        .add_admin("new@example.com", AdminStatus::Pending)
        .await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(common::VIEWER_EMAIL).await;

    let response = app
        .post_form(
            &format!("/admin/admins/{}/approve", pending.id),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
}
