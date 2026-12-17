//! The website in each offered language (roadmap 6.2): `/bn` and
//! `/bn/...` addresses, `hreflang` links, the language menu and the site's
//! own words in each language. The tests run with `LOCALES=en,bn`.

mod common;

use std::sync::atomic::Ordering;

use common::TestApp;
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

const BASE: &str = "http://localhost:3000";

#[tokio::test]
async fn the_landing_page_has_an_address_per_language() {
    let app = TestApp::new().await;

    let english = app.get("/", None).await;
    let bangla = app.get("/bn", None).await;

    assert_eq!(bangla.status, StatusCode::OK);
    assert!(bangla.body.contains("<html lang=\"bn\""));
    assert!(bangla.body.contains("KMP.BD আপনার পকেটে"));
    assert!(
        bangla
            .body
            .contains(&format!(r#"<link rel="canonical" href="{BASE}/bn">"#))
    );
    for page in [&english, &bangla] {
        assert!(
            page.body.contains(&format!(
                r#"<link rel="alternate" hreflang="en" href="{BASE}/">"#
            )),
            "{}",
            page.body
        );
        assert!(page.body.contains(&format!(
            r#"<link rel="alternate" hreflang="bn" href="{BASE}/bn">"#
        )));
        assert!(page.body.contains(&format!(
            r#"<link rel="alternate" hreflang="x-default" href="{BASE}/">"#
        )));
    }
}

#[tokio::test]
async fn the_default_language_code_shows_the_home_page_with_its_canonical_address() {
    let app = TestApp::new().await;

    let english = app.get("/en", None).await;

    assert_eq!(english.status, StatusCode::OK);
    assert!(english.body.contains("<html lang=\"en\""));
    assert!(
        english
            .body
            .contains(&format!(r#"<link rel="canonical" href="{BASE}/">"#))
    );
}

#[tokio::test]
async fn each_language_is_kept_in_memory_with_its_own_etag() {
    let app = TestApp::new().await;
    let first = app.get("/bn", None).await;
    let reads = app.fakes.landing.reads.load(Ordering::SeqCst);
    let etag = first.header("etag").unwrap().to_owned();

    let again = app
        .send(
            Request::builder()
                .method(Method::GET)
                .uri("http://localhost/bn")
                .header(header::HOST, "localhost")
                .header(header::IF_NONE_MATCH, &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let english = app.get("/", None).await;

    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(app.fakes.landing.reads.load(Ordering::SeqCst), reads);
    assert_ne!(english.header("etag"), Some(etag.as_str()));
}

#[tokio::test]
async fn the_startup_render_covers_every_language() {
    let app = TestApp::new().await;

    app_web::landing_cache::warm(&app.router, app.fakes.site.locales.all()).await;
    let reads = app.fakes.landing.reads.load(Ordering::SeqCst);
    app.get("/", None).await;
    app.get("/bn", None).await;

    assert_eq!(app.fakes.landing.reads.load(Ordering::SeqCst), reads);
}

#[tokio::test]
async fn the_menu_footer_and_section_labels_are_in_the_page_language() {
    let app = TestApp::new().await;

    let english = app.get("/", None).await;
    let bangla = app.get("/bn", None).await;

    for (text, link) in [
        ("FAQ", "/faq"),
        ("Privacy policy", "/privacy"),
        ("Terms of service", "/terms"),
    ] {
        assert!(english.body.contains(&format!("href=\"{link}\"")), "{link}");
        assert!(english.body.contains(text), "{text}");
    }
    assert!(english.body.contains("See what it does"));
    for (text, link) in [
        ("প্রশ্নোত্তর", "/bn/faq"),
        ("গোপনীয়তা নীতি", "/bn/privacy"),
        ("ব্যবহারের শর্তাবলি", "/bn/terms"),
    ] {
        assert!(bangla.body.contains(&format!("href=\"{link}\"")), "{link}");
        assert!(bangla.body.contains(text), "{text}");
    }
    for english_word in [
        "See what it does",
        "Privacy policy",
        "Get the app<",
        "Coming soon",
    ] {
        assert!(!bangla.body.contains(english_word), "{english_word}");
    }
    assert!(bangla.body.contains("শীঘ্রই আসছে"));
    assert!(bangla.body.contains("href=\"/bn#download\""));
}

#[tokio::test]
async fn the_language_menu_leads_to_the_same_page_in_each_language() {
    let app = TestApp::new().await;

    let home = app.get("/", None).await;
    let faq = app.get("/bn/contact", None).await;

    assert!(home.body.contains(r#"aria-label="Language""#));
    assert!(
        home.body
            .contains(r#"<a href="/bn" hreflang="bn" lang="bn""#),
        "{}",
        home.body
    );
    assert!(home.body.contains("বাংলা"));
    assert!(faq.body.contains(r#"aria-label="ভাষা""#));
    assert!(
        faq.body
            .contains(r#"<a href="/contact" hreflang="en" lang="en""#)
    );
    // The language shown is marked, not linked.
    assert!(faq.body.contains(r#"aria-current="true" lang="bn""#));
}

#[tokio::test]
async fn a_page_in_one_language_has_no_language_menu() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.post_form(
        "/admin/pages/new",
        "slug=only-english&title%5Ben%5D=Only+English&body%5Ben%5D=Hello.&published=true",
        Some(&cookie),
        false,
    )
    .await;

    let page = app.get("/only-english", None).await;

    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert!(!page.body.contains(r#"aria-label="Language""#));
    assert!(!page.body.contains("hreflang=\"x-default\""));
}

#[tokio::test]
async fn the_app_view_has_no_language_menu() {
    let app = TestApp::new().await;

    let page = app.get("/bn/contact?view=app", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains(r#"aria-label="ভাষা""#));
}

#[tokio::test]
async fn the_sitemap_lists_the_landing_page_in_each_language() {
    let app = TestApp::new().await;

    let sitemap = app.get("/sitemap.xml", None).await;

    assert!(sitemap.body.contains(&format!("<loc>{BASE}/</loc>")));
    assert!(sitemap.body.contains(&format!("<loc>{BASE}/bn</loc>")));
    assert!(sitemap.body.contains(&format!(
        r#"<xhtml:link rel="alternate" hreflang="bn" href="{BASE}/bn"/>"#
    )));
}

#[tokio::test]
async fn an_unknown_language_is_not_found() {
    let app = TestApp::new().await;

    let page = app.get("/xx", None).await;

    assert_eq!(page.status, StatusCode::NOT_FOUND);
}
