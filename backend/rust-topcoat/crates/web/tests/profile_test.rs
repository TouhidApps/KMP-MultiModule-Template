mod common;

use common::{ADMIN_EMAIL, PASSWORD, TestApp, VIEWER_EMAIL};
use http::StatusCode;

fn form_value(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('@', "%40")
        .replace('&', "%26")
        .replace(' ', "+")
}

#[tokio::test]
async fn every_admin_reaches_their_profile_from_the_header() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let dashboard = app.get("/admin", Some(&cookie)).await;
    let profile = app.get("/admin/profile", Some(&cookie)).await;

    assert!(dashboard.body.contains(r#"href="/admin/profile""#));
    assert_eq!(profile.status, StatusCode::OK);
    assert!(
        profile.body.contains("<title>My profile · "),
        "a real tab title"
    );
    for text in [
        "My profile",
        "Save name",
        "Change email",
        "Change password",
        "You are signed in only here.",
    ] {
        assert!(profile.body.contains(text), "missing {text}");
    }
}

#[tokio::test]
async fn admins_rename_themselves() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let saved = app
        .post_form(
            "/admin/profile/name",
            "name=Ada+Lovelace",
            Some(&cookie),
            true,
        )
        .await;
    let empty = app
        .post_form("/admin/profile/name", "name=+", Some(&cookie), true)
        .await;
    let page = app.get("/admin/profile", Some(&cookie)).await;

    assert!(saved.body.contains("Name saved."));
    assert!(empty.body.contains("Enter your name."));
    assert!(
        page.body.contains("Ada Lovelace"),
        "the header shows the new name"
    );
}

#[tokio::test]
async fn changing_the_email_needs_the_current_password() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let wrong = app
        .post_form(
            "/admin/profile/email",
            "email=new%40example.com&current_password=wrong",
            Some(&cookie),
            true,
        )
        .await;
    let changed = app
        .post_form(
            "/admin/profile/email",
            &format!(
                "email=new%40example.com&current_password={}",
                form_value(PASSWORD)
            ),
            Some(&cookie),
            true,
        )
        .await;

    assert!(wrong.body.contains("That is not your current password."));
    assert!(changed.body.contains("Email changed."));
    let notice = app.fakes.mailer.sent().pop().unwrap();
    assert_eq!(notice.to, ADMIN_EMAIL, "the old address is told");
    app.sign_in_as("new@example.com").await;
}

#[tokio::test]
async fn a_new_password_signs_out_every_other_session() {
    let app = TestApp::new().await;
    let here = app.sign_in().await;
    let elsewhere = app.sign_in().await;
    let new = "a brand new passphrase";

    let mismatch = app
        .post_form(
            "/admin/profile/password",
            &format!(
                "current_password={}&password={}&password_confirmation=other",
                form_value(PASSWORD),
                form_value(new)
            ),
            Some(&here),
            true,
        )
        .await;
    let changed = app
        .post_form(
            "/admin/profile/password",
            &format!(
                "current_password={}&password={n}&password_confirmation={n}",
                form_value(PASSWORD),
                n = form_value(new)
            ),
            Some(&here),
            true,
        )
        .await;

    assert!(mismatch.body.contains("The passwords do not match."));
    assert!(
        !mismatch.body.contains(new),
        "passwords are never echoed back"
    );
    assert!(changed.body.contains("Password changed."));
    assert_eq!(
        app.get("/admin/profile", Some(&here)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/admin/profile", Some(&elsewhere)).await.status,
        StatusCode::SEE_OTHER,
        "the other session is gone"
    );
}

#[tokio::test]
async fn admins_sign_out_their_other_sessions() {
    let app = TestApp::new().await;
    let here = app.sign_in().await;
    let elsewhere = app.sign_in().await;

    let page = app.get("/admin/profile", Some(&here)).await;
    let response = app
        .post_form("/admin/profile/sign-out-others", "", Some(&here), true)
        .await;

    assert!(page.body.contains("1 other browser or device"));
    assert!(response.body.contains("Signed out 1 other session."));
    assert_eq!(
        app.get("/admin", Some(&elsewhere)).await.status,
        StatusCode::SEE_OTHER
    );
    assert_eq!(app.get("/admin", Some(&here)).await.status, StatusCode::OK);
}
