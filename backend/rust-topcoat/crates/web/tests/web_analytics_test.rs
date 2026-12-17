//! Web analytics (roadmap 5.5): what the website counts, the store redirect
//! and the admin page.

mod common;

use app_domain::app_status::Platform;
use common::{TestApp, TestResponse, VIEWER_EMAIL};
use http::{Request, StatusCode};
use topcoat::router::Body;

const PAGE: &str = "/admin/web-analytics";
const STORE: &str = "https://play.google.com/store/apps/details?id=bd.kmp.app";
const BROWSER: (&str, &str) = ("user-agent", "Mozilla/5.0 (Linux; Android 16) Chrome/140.0");

async fn open(app: &TestApp, uri: &str, headers: &[(&str, &str)]) -> TestResponse {
    let mut request = Request::builder()
        .uri(format!("http://localhost{uri}"))
        .header("host", "localhost");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    app.send(request.body(Body::empty()).unwrap()).await
}

/// What was counted so far, as `kind name count`.
async fn counted(app: &TestApp) -> Vec<String> {
    app.web_analytics.save_counted().await.unwrap();
    app.fakes.web_analytics.rows()
}

#[tokio::test]
async fn pages_opened_in_a_browser_are_counted_without_cookies() {
    let app = TestApp::new().await;
    let home = open(
        &app,
        "/?utm_source=news&utm_medium=email&utm_source=twice",
        &[BROWSER, ("referer", "https://mail.example.com/inbox?id=7")],
    )
    .await;
    open(&app, "/faq", &[BROWSER, ("referer", "http://localhost/")]).await;

    assert_eq!(home.status, StatusCode::OK);
    assert_eq!(home.header("set-cookie"), None);
    assert_eq!(
        home.body.matches("<script").count(),
        home.body
            .matches(r#"<script type="application/ld+json">"#)
            .count(),
        "no tracking script: only data for search engines"
    );
    assert_eq!(
        counted(&app).await,
        [
            "view / 1",
            "view /faq 1",
            "visit / 1",
            "source news 1",
            "campaign news / email 1"
        ]
    );
}

#[tokio::test]
async fn robots_opt_outs_prefetches_missing_pages_and_the_app_do_not_count() {
    let app = TestApp::new().await;
    for (uri, headers) in [
        ("/", vec![]),
        (
            "/",
            vec![("user-agent", "Mozilla/5.0 (compatible; Googlebot/2.1)")],
        ),
        ("/", vec![BROWSER, ("dnt", "1")]),
        ("/", vec![BROWSER, ("sec-gpc", "1")]),
        ("/", vec![BROWSER, ("sec-purpose", "prefetch;prerender")]),
        ("/no-such-page", vec![BROWSER]),
        ("/faq?view=app", vec![BROWSER]),
        ("/robots.txt", vec![BROWSER]),
        ("/auth/login", vec![BROWSER]),
        ("/api/v1/faqs", vec![BROWSER]),
    ] {
        open(&app, uri, &headers).await;
        assert_eq!(
            counted(&app).await,
            Vec::<String>::new(),
            "{uri} {headers:?}"
        );
    }
}

#[tokio::test]
async fn store_buttons_are_counted_and_lead_to_the_store() {
    let app = TestApp::prod().await;
    app.set_store_url(Platform::Android, STORE).await;

    let home = open(&app, "/", &[]).await;
    assert!(home.body.contains("href=\"/go/android\""), "{}", home.body);
    assert!(!home.body.contains("href=\"/go/ios\""));
    let clicked = open(&app, "/go/android?to=https://evil.com", &[BROWSER]).await;
    assert_eq!(clicked.status, StatusCode::FOUND);
    assert_eq!(clicked.header("location"), Some(STORE));
    assert_eq!(clicked.header("cache-control"), Some("no-store"));
    assert_eq!(counted(&app).await, ["store_click android 1"]);

    for missing in ["/go/ios", "/go/evil"] {
        let answer = open(&app, missing, &[BROWSER]).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{missing}");
    }
    let robots = open(&app, "/robots.txt", &[]).await;
    assert!(robots.body.contains("Disallow: /go/"));
}

#[tokio::test]
async fn viewers_see_the_report_and_others_nothing() {
    let app = TestApp::new().await;
    app.set_store_url(Platform::Android, STORE).await;
    app.add_viewer().await;
    app.add_admin_with_permissions("faq@example.com", &["faqs.view"])
        .await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;
    open(
        &app,
        "/",
        &[BROWSER, ("referer", "https://www.google.com/")],
    )
    .await;
    open(&app, "/go/android", &[BROWSER]).await;
    counted(&app).await;

    let page = app.get(PAGE, Some(&cookie)).await;
    for text in [
        "google.com",
        "1 in 30 days · most in a day 1",
        "Store button clicks",
        "Android",
        "None in these days.",
    ] {
        assert!(page.body.contains(text), "{text}");
    }
    let week = app.get(&format!("{PAGE}?days=7"), Some(&cookie)).await;
    assert!(week.body.contains("1 in 7 days"));
    let odd = app.get(&format!("{PAGE}?days=x"), Some(&cookie)).await;
    assert!(odd.status.is_client_error());

    let other = app.sign_in_as("faq@example.com").await;
    let hidden = app.get(PAGE, Some(&other)).await;
    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
}
