//! The public site: landing page, legal pages, robots.txt and sitemap.

mod common;

use app_domain::{app_status::Platform, auth::AdminStatus, testing::TEST_PASSWORD};
use common::TestApp;
use http::StatusCode;

#[tokio::test]
async fn landing_page_is_public_branded_and_indexable() {
    let app = TestApp::new().await;

    let page = app.get("/", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("KMP.BD"));
    assert!(
        !page.body.contains("noindex"),
        "search engines may index it"
    );
    assert!(page.body.contains(r#"<meta name="description""#));
    assert!(
        page.body
            .contains(r#"<link rel="canonical" href="http://localhost:3000/">"#)
    );
    assert!(page.body.contains(r#"property="og:title""#));
    for section in ["id=\"features\"", "id=\"download\""] {
        assert!(page.body.contains(section), "missing {section}");
    }
    assert!(
        !page.body.contains("id=\"faq\""),
        "the FAQ section shows once there are FAQs (faqs_test.rs)"
    );
}

#[tokio::test]
async fn store_buttons_use_the_urls_set_on_the_app_status_page() {
    let app = TestApp::new().await;
    let owner = app
        .fakes
        .add_admin("store@example.com", AdminStatus::Active)
        .await;
    let _ = TEST_PASSWORD;
    app.fakes
        .app_status_service()
        .update_release_policy(
            &owner.actor(),
            Platform::Android,
            app_domain::app_status::ReleasePolicyInput {
                latest_version: "1.0.0".into(),
                latest_build: 1,
                min_supported_build: 1,
                store_url: "https://play.google.com/store/apps/details?id=bd.kmp.app".into(),
                soft_update_enabled: true,
                remind_after_hours: 24,
                message: None,
            },
        )
        .await
        .unwrap();

    let page = app.get("/", None).await;

    assert!(
        page.body
            .contains("https://play.google.com/store/apps/details?id=bd.kmp.app")
    );
    assert!(
        page.body.contains("Coming soon"),
        "iOS has no store URL yet"
    );
}

#[tokio::test]
async fn legal_pages_are_public() {
    let app = TestApp::new().await;

    for path in ["/privacy", "/terms"] {
        let page = app.get(path, None).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        assert!(page.body.contains("KMP.BD"), "{path}");
    }
}

#[tokio::test]
async fn robots_and_sitemap_keep_crawlers_on_the_public_site() {
    let app = TestApp::new().await;

    let robots = app.get("/robots.txt", None).await;
    assert_eq!(robots.status, StatusCode::OK);
    assert!(robots.body.contains("Disallow: /admin"));
    assert!(robots.body.contains("Disallow: /auth"));
    assert!(
        robots
            .body
            .contains("Sitemap: http://localhost:3000/sitemap.xml")
    );

    let sitemap = app.get("/sitemap.xml", None).await;
    assert_eq!(sitemap.status, StatusCode::OK);
    for path in ["/", "/privacy", "/terms"] {
        assert!(
            sitemap
                .body
                .contains(&format!("<loc>http://localhost:3000{path}</loc>"))
        );
    }
    assert!(!sitemap.body.contains("/admin"));
}

#[tokio::test]
async fn the_admin_panel_lives_under_admin() {
    let app = TestApp::new().await;

    let signed_out = app.get("/admin", None).await;
    assert_eq!(signed_out.status, StatusCode::SEE_OTHER);

    let cookie = app.sign_in().await;
    let dashboard = app.get("/admin", Some(&cookie)).await;
    assert!(dashboard.body.contains("Dashboard"));
    assert_eq!(
        app.get("/users", Some(&cookie)).await.status,
        StatusCode::NOT_FOUND
    );
}
