//! `robots.txt`, `sitemap.xml`, `site.webmanifest` and `app-ads.txt`
//! (roadmap 6.4).

mod common;

use app_core::clock::Clock;
use common::TestApp;
use http::StatusCode;

const FAQ_IN_TWO_LANGUAGES: &str = "question%5Ben%5D=Is+it+free%3F&answer%5Ben%5D=Yes.\
     &question%5Bbn%5D=%E0%A6%AB%E0%A7%8D%E0%A6%B0%E0%A6%BF%3F&answer%5Bbn%5D=%E0%A6%B9%E0%A7%8D%E0%A6%AF%E0%A6%BE%E0%A6%81%E0%A5%A4&active=true";

#[tokio::test]
async fn production_lets_search_engines_index_the_public_site_only() {
    let app = TestApp::prod().await;

    let robots = app.get("/robots.txt", None).await;
    let home = app.get("/", None).await;

    assert_eq!(robots.status, StatusCode::OK);
    assert_eq!(
        robots.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    for line in [
        "Allow: /",
        "Disallow: /admin",
        "Disallow: /auth",
        "Disallow: /go/",
    ] {
        assert!(robots.body.contains(line), "{line}");
    }
    assert!(
        robots
            .body
            .contains("Sitemap: http://localhost:3000/sitemap.xml")
    );
    assert!(
        home.body
            .contains(r#"<meta name="robots" content="index, follow">"#)
    );
    assert_eq!(home.header("x-robots-tag"), None);
}

#[tokio::test]
async fn uat_keeps_search_engines_out_of_everything() {
    let app = TestApp::new().await;

    let robots = app.get("/robots.txt", None).await;
    let home = app.get("/", None).await;
    let sitemap = app.get("/sitemap.xml", None).await;

    assert_eq!(robots.body, "User-agent: *\nDisallow: /\n");
    assert!(
        home.body
            .contains(r#"<meta name="robots" content="noindex, nofollow">"#)
    );
    assert!(!home.body.contains("index, follow"));
    assert_eq!(home.header("x-robots-tag"), Some("noindex, nofollow"));
    assert_eq!(sitemap.header("x-robots-tag"), Some("noindex, nofollow"));
}

#[tokio::test]
async fn the_sitemap_links_each_page_to_its_translations() {
    let app = TestApp::prod().await;
    let cookie = app.sign_in().await;
    app.post_form("/admin/faqs/new", FAQ_IN_TWO_LANGUAGES, Some(&cookie), true)
        .await;

    let sitemap = app.get("/sitemap.xml", None).await.body;

    assert!(sitemap.contains(r#"xmlns:xhtml="http://www.w3.org/1999/xhtml""#));
    let faq = sitemap
        .split("<url>")
        .find(|url| url.contains("<loc>http://localhost:3000/faq</loc>"))
        .expect("the FAQ page");
    assert!(faq.contains(
        r#"<xhtml:link rel="alternate" hreflang="en" href="http://localhost:3000/faq"/>"#
    ));
    assert!(faq.contains(
        r#"<xhtml:link rel="alternate" hreflang="bn" href="http://localhost:3000/bn/faq"/>"#
    ));
    assert!(faq.contains(
        r#"<xhtml:link rel="alternate" hreflang="x-default" href="http://localhost:3000/faq"/>"#
    ));
    assert!(sitemap.contains("<loc>http://localhost:3000/bn/faq</loc>"));
    let home = sitemap
        .split("<url>")
        .find(|url| url.contains("<loc>http://localhost:3000/</loc>"))
        .expect("the landing page");
    assert!(!home.contains("<lastmod>"), "never saved yet");
}

#[tokio::test]
async fn the_landing_page_says_when_it_last_changed() {
    let app = TestApp::prod().await;
    let cookie = app.sign_in().await;
    app.post_form(
        "/admin/landing/save",
        "revision=0&hero_title%5Ben%5D=New+title",
        Some(&cookie),
        true,
    )
    .await;

    let sitemap = app.get("/sitemap.xml", None).await.body;

    let today = app.fakes.clock.now().format("%Y-%m-%d").to_string();
    assert!(sitemap.contains(&format!(
        "<loc>http://localhost:3000/</loc><lastmod>{today}</lastmod>"
    )));
}

#[tokio::test]
async fn phones_can_add_the_site_to_the_home_screen() {
    let app = TestApp::new().await;

    let manifest = app.get("/site.webmanifest", None).await;
    let home = app.get("/", None).await;

    assert_eq!(manifest.status, StatusCode::OK);
    assert_eq!(
        manifest.header("content-type"),
        Some("application/manifest+json")
    );
    let json: serde_json::Value = serde_json::from_str(&manifest.body).unwrap();
    assert_eq!(json["name"], "KMP.BD");
    assert_eq!(json["start_url"], "/");
    assert_eq!(json["display"], "standalone");
    let icons = json["icons"].as_array().unwrap();
    for size in ["192x192", "512x512"] {
        let icon = icons.iter().find(|icon| icon["sizes"] == size).expect(size);
        assert_eq!(icon["type"], "image/png");
        let png = app.get(icon["src"].as_str().unwrap(), None).await;
        assert_eq!(png.status, StatusCode::OK, "{size}");
        assert!(png.bytes.starts_with(b"\x89PNG"));
    }
    assert!(
        home.body
            .contains(r#"<link rel="manifest" href="/site.webmanifest">"#)
    );
    assert!(
        home.body
            .contains(r#"<link rel="apple-touch-icon" href="/static/icon-180.png?v="#)
    );
    assert!(
        home.body
            .contains(r##"<meta name="theme-color" content="#4f46e5">"##)
    );
}

#[tokio::test]
async fn app_ads_txt_is_served_only_when_admins_write_it() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let before = app.get("/app-ads.txt", None).await;
    let saved = app
        .post_form(
            "/admin/settings/save",
            "_module=landing&landing.app_ads_txt=google.com%2C+pub-0000000000000000%2C+DIRECT%2C+f08c47fec0942fa0",
            Some(&cookie),
            true,
        )
        .await;
    let after = app.get("/app-ads.txt", None).await;

    assert_eq!(before.status, StatusCode::NOT_FOUND);
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);
    assert_eq!(after.status, StatusCode::OK);
    assert_eq!(
        after.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(
        after.body,
        "google.com, pub-0000000000000000, DIRECT, f08c47fec0942fa0\n"
    );
}
