//! Motion stays subtle and respects people who ask for less of it.

mod common;

use common::TestApp;

#[tokio::test]
async fn the_stylesheet_turns_motion_off_on_request() {
    let app = TestApp::new().await;

    let css = app.get("/static/app.css", None).await.body;

    assert!(
        css.contains("prefers-reduced-motion"),
        "reduced-motion rules are kept"
    );
    assert!(css.contains("@keyframes enter"));
    assert!(css.contains(".page-progress"));
}

#[tokio::test]
async fn admin_pages_have_a_progress_bar_and_public_pages_stay_script_free() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let admin = app.get("/admin", Some(&cookie)).await.body;
    let landing = app.get("/", None).await.body;

    assert!(admin.contains(r#"class="page-progress""#));
    assert!(!landing.contains("page-progress"));
    assert_eq!(
        landing.matches("<script").count(),
        landing
            .matches(r#"<script type="application/ld+json">"#)
            .count(),
        "the landing page has no JavaScript, only data for search engines"
    );
}
