//! Quality gates for the public website (roadmap 6.6). Every public page, in
//! each language and with the cookie banner or Google Analytics on, must
//! have its search tags, one `h1`, alt text on every picture and no script
//! that holds up the page; the stylesheet and scripts stay within a size
//! budget. A new public page belongs in [`public_pages`].

mod common;

use app_core::locale::Localized;
use app_domain::{
    auth::AdminStatus,
    landing::{LandingContent, Screenshot},
};
use common::{TestApp, TestResponse};
use http::StatusCode;

/// The stylesheet, uncompressed (Tailwind keeps only the classes in use).
const CSS_BUDGET_BYTES: usize = 80 * 1024;
/// htmx, the admin panel's only script. Public pages have none of their own.
const JS_BUDGET_BYTES: usize = 60 * 1024;
/// Longer descriptions are cut off in search results.
const MAX_DESCRIPTION_CHARS: usize = 160;

const FAQ: &str = "question%5Ben%5D=Is+it+free%3F&answer%5Ben%5D=Yes.\
     &question%5Bbn%5D=%E0%A6%AB%E0%A7%8D%E0%A6%B0%E0%A6%BF%3F&answer%5Bbn%5D=%E0%A6%B9%E0%A7%8D%E0%A6%AF%E0%A6%BE%E0%A6%81%E0%A5%A4&active=true";

/// A site with everything a page can show: pictures, FAQs, a page, the
/// cookie banner.
async fn full_site() -> TestApp {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    for (path, form) in [
        ("/admin/faqs/new", FAQ.to_owned()),
        (
            "/admin/pages/new",
            "slug=about-us&title%5Ben%5D=About+us&body%5Ben%5D=%23%23+Who+we+are%0A%0AA+small+team.&published=true"
                .to_owned(),
        ),
        (
            "/admin/settings/save",
            "_module=landing&landing.google_analytics_id=G-TEST1234".to_owned(),
        ),
    ] {
        let response = app.post_form(path, &form, Some(&cookie), true).await;
        assert!(response.status.is_success() || response.status.is_redirection(), "{path}");
    }
    let owner = app
        .fakes
        .add_admin("writer@example.com", AdminStatus::Active)
        .await
        .actor();
    let picture = |alt: &str| Screenshot {
        image_url: "https://cdn.example.com/screen.png".into(),
        alt: Localized::new().with("en", alt),
    };
    app.fakes
        .landing_service()
        .save(
            &owner,
            0,
            LandingContent {
                hero_image_url: "https://cdn.example.com/hero.png".into(),
                hero_image_alt: Localized::new().with("en", "The app's home screen"),
                screenshots: vec![picture("Settings"), picture("Profile")],
                ..LandingContent::default()
            },
        )
        .await
        .unwrap();
    app
}

/// Every public page, as `(path, cookie)`.
fn public_pages() -> Vec<(&'static str, Option<&'static str>)> {
    let paths = [
        "/",
        "/bn",
        "/en",
        "/faq",
        "/bn/faq",
        "/contact",
        "/bn/contact",
        "/contact?sent=1",
        "/privacy",
        "/bn/privacy",
        "/terms",
        "/bn/terms",
        "/cookies",
        "/bn/cookies",
        "/about-us",
        "/bn/faq?view=app",
    ];
    let mut pages: Vec<_> = paths.into_iter().map(|path| (path, None)).collect();
    for cookie in ["__Host-consent=analytics", "__Host-consent=none"] {
        pages.push(("/", Some(cookie)));
        pages.push(("/faq", Some(cookie)));
    }
    pages
}

async fn each_page(app: &TestApp) -> Vec<(String, TestResponse)> {
    let mut pages = Vec::new();
    for (path, cookie) in public_pages() {
        let page = app.get(path, cookie).await;
        assert_eq!(page.status, StatusCode::OK, "{path}");
        pages.push((format!("{path} {}", cookie.unwrap_or_default()), page));
    }
    pages
}

/// Each `<name ...>` tag in `html`.
fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    html.match_indices(&open)
        .filter(|(at, _)| html[at + open.len()..].starts_with([' ', '>', '/']))
        .map(|(at, _)| {
            let end = html[at..].find('>').map_or(html.len(), |end| at + end + 1);
            &html[at..end]
        })
        .collect()
}

/// The value of `name="..."` in one tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn meta<'a>(html: &'a str, key: &str, name: &str) -> Option<&'a str> {
    tags(html, "meta")
        .into_iter()
        .find(|tag| attribute(tag, key) == Some(name))
        .and_then(|tag| attribute(tag, "content"))
}

#[tokio::test]
async fn every_public_page_has_its_search_and_preview_tags() {
    let app = full_site().await;

    for (page, response) in each_page(&app).await {
        let html = response.body.as_str();
        let title = tags(html, "title");
        assert_eq!(title.len(), 1, "{page}: one <title>");
        assert!(
            attribute(tags(html, "html")[0], "lang").is_some_and(|lang| !lang.is_empty()),
            "{page}: <html lang>"
        );
        let description = meta(html, "name", "description").unwrap_or_default();
        assert!(!description.is_empty(), "{page}: description");
        assert!(
            description.chars().count() <= MAX_DESCRIPTION_CHARS,
            "{page}: description of {} characters",
            description.chars().count()
        );
        let canonical = tags(html, "link")
            .into_iter()
            .filter(|tag| attribute(tag, "rel") == Some("canonical"))
            .count();
        assert_eq!(canonical, 1, "{page}: one canonical");
        for property in ["og:title", "og:description", "og:url", "og:image"] {
            assert!(
                meta(html, "property", property).is_some_and(|value| !value.is_empty()),
                "{page}: {property}"
            );
        }
        assert!(meta(html, "name", "viewport").is_some(), "{page}: viewport");
    }
}

#[tokio::test]
async fn every_public_page_has_exactly_one_main_heading() {
    let app = full_site().await;

    for (page, response) in each_page(&app).await {
        assert_eq!(tags(&response.body, "h1").len(), 1, "{page}");
    }
}

#[tokio::test]
async fn every_picture_has_alt_text_unless_it_is_decoration() {
    let app = full_site().await;
    let home = app.get("/", None).await;
    let described = tags(&home.body, "img")
        .into_iter()
        .filter(|img| attribute(img, "alt").is_some_and(|alt| !alt.is_empty()))
        .count();
    // The hero picture and two screenshots were checked, not only the logo.
    assert_eq!(described, 3);

    for (page, response) in each_page(&app).await {
        for img in tags(&response.body, "img") {
            let alt = attribute(img, "alt");
            assert!(alt.is_some(), "{page}: {img} has no alt");
            // An empty alt is only for the logo, next to the app's name.
            if alt == Some("") {
                assert!(
                    img.contains("/static/logo.svg"),
                    "{page}: {img} needs a description"
                );
            }
        }
    }
}

#[tokio::test]
async fn no_script_holds_up_a_public_page() {
    let app = full_site().await;
    let accepted = app.get("/", Some("__Host-consent=analytics")).await;
    // Google's script was checked too.
    assert!(
        tags(&accepted.body, "script")
            .iter()
            .any(|script| attribute(script, "src").is_some())
    );

    for (page, response) in each_page(&app).await {
        for script in tags(&response.body, "script") {
            if attribute(script, "src").is_some() {
                assert!(
                    script.contains(" async") || script.contains(" defer"),
                    "{page}: {script} blocks the page"
                );
            } else {
                // Inline: search data, or the few bytes that start Google
                // Analytics after the visitor accepted it.
                let json_ld = attribute(script, "type") == Some("application/ld+json");
                let analytics = page.contains("consent=analytics");
                assert!(json_ld || analytics, "{page}: inline {script}");
            }
        }
        if !page.contains("consent=analytics") {
            assert!(
                !response.body.contains("<script src"),
                "{page}: no script of its own"
            );
        }
    }
}

#[tokio::test]
async fn the_stylesheet_and_scripts_stay_within_budget() {
    let app = TestApp::new().await;
    let page = app.get("/", None).await;
    let stylesheet = tags(&page.body, "link")
        .into_iter()
        .find(|tag| attribute(tag, "rel") == Some("stylesheet"))
        .and_then(|tag| attribute(tag, "href"))
        .expect("a stylesheet")
        .to_owned();

    let css = app.get(&stylesheet, None).await;
    let htmx = app.get(app_web::static_files::HTMX_URL, None).await;

    assert_eq!(css.status, StatusCode::OK);
    assert!(
        css.bytes.len() <= CSS_BUDGET_BYTES,
        "app.css is {} bytes, over {CSS_BUDGET_BYTES}",
        css.bytes.len()
    );
    assert_eq!(htmx.status, StatusCode::OK);
    assert!(
        htmx.bytes.len() <= JS_BUDGET_BYTES,
        "htmx is {} bytes, over {JS_BUDGET_BYTES}",
        htmx.bytes.len()
    );
    assert_eq!(
        tags(&page.body, "link")
            .into_iter()
            .filter(|tag| attribute(tag, "rel") == Some("stylesheet"))
            .count(),
        1,
        "one stylesheet"
    );
}
