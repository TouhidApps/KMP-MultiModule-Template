//! The public site: landing page, legal pages, robots.txt and sitemap.

mod common;

use app_domain::app_status::Platform;
use common::TestApp;
use http::StatusCode;

#[tokio::test]
async fn landing_page_is_public_branded_and_indexable() {
    let app = TestApp::prod().await;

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
async fn store_buttons_show_for_the_urls_set_on_the_app_status_page() {
    let app = TestApp::new().await;
    app.set_store_url(
        Platform::Android,
        "https://play.google.com/store/apps/details?id=bd.kmp.app",
    )
    .await;

    let page = app.get("/", None).await;

    assert!(page.body.contains("href=\"/go/android\""));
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
    let app = TestApp::prod().await;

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

/// The JSON-LD blocks of a page, parsed.
fn json_ld(body: &str) -> Vec<serde_json::Value> {
    body.split("<script type=\"application/ld+json\">")
        .skip(1)
        .map(|rest| {
            let json = rest.split("</script>").next().unwrap();
            serde_json::from_str(json).expect("valid JSON-LD")
        })
        .collect()
}

#[tokio::test]
async fn every_public_page_has_a_share_picture_social_networks_can_show() {
    let app = TestApp::new().await;

    for path in ["/", "/privacy", "/terms", "/faq"] {
        let page = app.get(path, None).await;
        assert!(
            page.body.contains(
                r#"<meta property="og:image" content="http://localhost:3000/static/share.png?v="#
            ),
            "{path}: a PNG, by its full address"
        );
        assert!(
            page.body
                .contains(r#"<meta property="og:image:width" content="1200">"#)
        );
        assert!(
            page.body
                .contains(r#"<meta property="og:image:height" content="630">"#)
        );
        assert!(
            page.body
                .contains(r#"<meta name="twitter:card" content="summary_large_image">"#)
        );
        assert!(!page.body.contains("logo.svg?v=\"><meta"), "{path}");
    }

    let picture = app.get("/static/share.png", None).await;
    assert_eq!(picture.status, StatusCode::OK);
    assert_eq!(picture.header("content-type"), Some("image/png"));
    assert!(picture.bytes.starts_with(b"\x89PNG"));
}

#[tokio::test]
async fn the_landing_page_says_who_made_the_app_and_where_to_get_it() {
    let app = TestApp::new().await;
    app.set_store_url(
        Platform::Android,
        "https://play.google.com/store/apps/details?id=bd.kmp.app",
    )
    .await;

    let page = app.get("/", None).await;
    let blocks = json_ld(&page.body);

    assert_eq!(blocks.len(), 1);
    let graph = blocks[0]["@graph"].as_array().expect("a graph");
    let of_type = |kind: &str| {
        graph
            .iter()
            .find(|item| item["@type"] == kind)
            .unwrap_or_else(|| panic!("no {kind}"))
    };
    let organization = of_type("Organization");
    assert_eq!(organization["name"], "KMP.BD");
    assert_eq!(organization["url"], "http://localhost:3000/");
    let app_data = of_type("MobileApplication");
    assert_eq!(app_data["name"], "KMP.BD");
    assert_eq!(app_data["operatingSystem"], "Android");
    assert_eq!(
        app_data["installUrl"],
        serde_json::json!(["https://play.google.com/store/apps/details?id=bd.kmp.app"])
    );
    assert!(app_data["description"].as_str().unwrap().contains("KMP.BD"));
    assert!(
        !page.body.contains("\"FAQPage\""),
        "questions are marked up once, on /faq"
    );
}

#[tokio::test]
async fn the_landing_page_has_its_own_title_and_description() {
    let app = TestApp::new().await;

    let page = app.get("/", None).await;

    assert!(!page.body.contains("<title>Home ·"));
    assert!(
        page.body
            .contains("<title>KMP.BD · Android, iOS, desktop and web</title>")
    );
    assert!(page.body.contains(
        r#"<meta name="description" content="KMP.BD for Android, iOS, desktop and the web."#
    ));
}
