//! Cookie consent on the website (roadmap 6.5): a banner only while
//! something needs consent, reject as easy as accept, the choice kept in a
//! cookie, and nothing loaded before it.

mod common;

use common::{TestApp, TestResponse};
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

const ID: &str = "G-TEST1234";
const ACCEPTED: &str = "__Host-consent=analytics";
const REJECTED: &str = "__Host-consent=none";
const TAG: &str = "https://www.googletagmanager.com/gtag/js?id=G-TEST1234";
const BANNER: &str = r#"action="/consent""#;

async fn with_analytics() -> TestApp {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let saved = app
        .post_form(
            "/admin/settings/save",
            &format!("_module=landing&landing.google_analytics_id={ID}"),
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);
    app
}

async fn get_with(app: &TestApp, uri: &str, headers: &[(&str, &str)]) -> TestResponse {
    let mut builder = Request::builder()
        .method(Method::GET)
        .uri(format!("http://localhost{uri}"))
        .header(header::HOST, "localhost");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    app.send(builder.body(Body::empty()).unwrap()).await
}

async fn choose(app: &TestApp, form: &str, headers: &[(&str, &str)]) -> TestResponse {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("http://localhost/consent")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    app.send(builder.body(Body::from(form.to_owned())).unwrap())
        .await
}

fn set_cookies(response: &TestResponse) -> Vec<String> {
    response
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn nothing_to_ask_without_anything_that_needs_consent() {
    let app = TestApp::new().await;

    let home = app.get("/", None).await;

    assert!(!home.body.contains(BANNER));
    assert!(!home.body.contains("googletagmanager"));
    assert!(!home.body.contains("Cookie settings"));
}

#[tokio::test]
async fn the_analytics_id_is_checked_on_save() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let saved = app
        .post_form(
            "/admin/settings/save",
            "_module=landing&landing.google_analytics_id=%3Cscript%3E",
            Some(&cookie),
            true,
        )
        .await;

    assert!(
        saved
            .body
            .contains("Enter a Google Analytics ID such as G-"),
        "{}",
        saved.body
    );
}

#[tokio::test]
async fn visitors_are_asked_first_and_nothing_loads_before_they_choose() {
    let app = with_analytics().await;

    for path in ["/", "/bn", "/faq"] {
        let page = app.get(path, None).await;
        assert!(page.body.contains(BANNER), "{path}");
        assert!(page.body.contains(r#"name="choice" value="reject""#));
        assert!(page.body.contains(r#"name="choice" value="accept""#));
        assert!(!page.body.contains("googletagmanager"), "{path}");
    }
    let bangla = app.get("/bn", None).await;
    assert!(bangla.body.contains("প্রত্যাখ্যান"));
    assert!(bangla.body.contains(r#"name="back" value="/bn""#));
}

#[tokio::test]
async fn accepting_keeps_the_choice_and_loads_analytics() {
    let app = with_analytics().await;
    app.get("/", None).await;

    let chosen = choose(&app, "choice=accept&back=%2Fbn", &[]).await;
    let home = app.get("/", Some(ACCEPTED)).await;

    assert_eq!(chosen.status, StatusCode::SEE_OTHER);
    assert_eq!(chosen.header("location"), Some("/bn"));
    let cookie = set_cookies(&chosen)
        .into_iter()
        .find(|cookie| cookie.starts_with(ACCEPTED))
        .expect("the choice is kept");
    for part in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=15552000"] {
        assert!(cookie.contains(part), "{cookie}");
    }
    assert!(home.body.contains(TAG), "{}", home.body);
    assert!(!home.body.contains(BANNER));
    assert!(home.body.contains("Cookie settings"));
    assert!(home.header("vary").unwrap_or_default().contains("Cookie"));
}

#[tokio::test]
async fn rejecting_loads_nothing_and_clears_analytics_cookies() {
    let app = with_analytics().await;

    let chosen = choose(&app, "choice=reject&back=%2F", &[]).await;
    let home = app.get("/", Some(REJECTED)).await;

    assert!(
        set_cookies(&chosen)
            .iter()
            .any(|cookie| cookie.starts_with(REJECTED))
    );
    assert!(
        set_cookies(&chosen)
            .iter()
            .any(|cookie| cookie.starts_with("_ga=") && cookie.contains("Max-Age=0")),
        "{:?}",
        set_cookies(&chosen)
    );
    assert!(!home.body.contains("googletagmanager"));
    assert!(!home.body.contains(BANNER));
}

#[tokio::test]
async fn a_browser_that_asks_not_to_be_tracked_is_not_asked() {
    let app = with_analytics().await;

    let home = get_with(&app, "/", &[("sec-gpc", "1")]).await;

    assert!(!home.body.contains(BANNER));
    assert!(!home.body.contains("googletagmanager"));
}

#[tokio::test]
async fn another_site_cannot_choose_for_the_visitor() {
    let app = with_analytics().await;

    let forged = choose(
        &app,
        "choice=accept&back=%2F",
        &[("sec-fetch-site", "cross-site")],
    )
    .await;
    let elsewhere = choose(&app, "choice=accept&back=%2F%2Fevil.example", &[]).await;
    let unknown = choose(&app, "choice=maybe&back=%2F", &[]).await;

    assert_eq!(forged.status, StatusCode::FORBIDDEN);
    assert_eq!(set_cookies(&forged), Vec::<String>::new());
    assert_eq!(elsewhere.header("location"), Some("/"));
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_cookie_page_shows_the_choice_and_lets_visitors_change_it() {
    let app = with_analytics().await;

    let english = app.get("/cookies", Some(ACCEPTED)).await;
    let bangla = app.get("/bn/cookies", None).await;

    assert_eq!(english.status, StatusCode::OK);
    assert!(english.body.contains("You accepted analytics cookies."));
    assert!(english.body.contains(r#"name="choice" value="reject""#));
    assert!(english.body.contains(r#"name="back" value="/cookies""#));
    assert_eq!(bangla.status, StatusCode::OK);
    assert!(bangla.body.contains("<html lang=\"bn\""));
    assert!(
        bangla
            .body
            .contains(r#"<a href="/cookies" hreflang="en" lang="en""#)
    );
}

#[tokio::test]
async fn the_cookie_page_says_when_nothing_needs_consent() {
    let app = TestApp::new().await;

    let page = app.get("/cookies", None).await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("only uses cookies it needs to work"));
    assert!(!page.body.contains(BANNER));
}

#[tokio::test]
async fn the_app_view_never_shows_the_banner() {
    let app = with_analytics().await;

    let page = app.get("/bn/faq?view=app", None).await;

    assert!(!page.body.contains(BANNER));
    assert!(!page.body.contains("googletagmanager"));
}
