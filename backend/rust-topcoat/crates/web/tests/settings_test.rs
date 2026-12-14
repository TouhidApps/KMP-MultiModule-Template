//! The settings page through the real router.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

#[tokio::test]
async fn the_page_lists_general_settings_with_their_defaults() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin/settings", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    for text in [
        "General",
        "Support email",
        "Default language",
        "Sent to the app",
        "Version 0",
    ] {
        assert!(response.body.contains(text), "missing {text}");
    }
    assert!(response.body.contains(r#"<option value="en" selected"#));
    assert!(
        response.body.contains(r#"href="/admin/settings""#),
        "sidebar link"
    );
}

#[tokio::test]
async fn saving_returns_the_form_with_a_notice() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            "/admin/settings/save",
            "_module=settings&settings.company_name=Acme+Ltd&settings.default_language=bn",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Settings saved."));
    assert!(response.body.contains(r#"value="Acme Ltd""#));
    assert!(response.body.contains("Version 1"));
    assert!(!response.body.contains("<html"), "a fragment, not a page");
}

#[tokio::test]
async fn invalid_values_keep_what_was_typed() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            "/admin/settings/save",
            "_module=settings&settings.website_url=acme.test",
            Some(&cookie),
            true,
        )
        .await;

    assert!(response.body.contains("Nothing was saved."));
    assert!(response.body.contains("starts with https://"));
    assert!(response.body.contains(r#"value="acme.test""#));
}

#[tokio::test]
async fn viewers_see_settings_but_cannot_change_them() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/settings", Some(&cookie)).await;
    let save = app
        .post_form(
            "/admin/settings/save",
            "_module=settings&settings.company_name=Nope",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("disabled"));
    assert!(!page.body.contains(">Save<"), "no save button");
    assert_eq!(save.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_unknown_module_is_not_found() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form("/admin/settings/save", "_module=nope", Some(&cookie), true)
        .await;

    assert_eq!(response.status, StatusCode::NOT_FOUND);
}
