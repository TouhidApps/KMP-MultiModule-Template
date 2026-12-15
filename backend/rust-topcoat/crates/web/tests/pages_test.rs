//! Pages (roadmap 2.1): the admin editor, the public site and the app API.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

/// A urlencoded form for a page; `title[en]` and friends are encoded.
fn page_form(slug: &str, title: &str, body: &str, published: bool, revision: u32) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|byte| match byte {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                    (byte as char).to_string()
                }
                b' ' => "+".to_owned(),
                other => format!("%{other:02X}"),
            })
            .collect::<String>()
    };
    let mut form = format!(
        "slug={}&{}={}&{}={}&revision={revision}",
        encode(slug),
        encode("title[en]"),
        encode(title),
        encode("body[en]"),
        encode(body)
    );
    if published {
        form.push_str("&published=true");
    }
    form
}

/// Creates a page through the admin form and returns its edit URL.
async fn create(app: &TestApp, cookie: &str, slug: &str, published: bool) -> String {
    let form = page_form(
        slug,
        "About us",
        "## Who we are\n\nA **small** team. [Write](mailto:hi@example.com)",
        published,
        0,
    );
    let response = app
        .post_form("/admin/pages/new", &form, Some(cookie), false)
        .await;
    assert_eq!(response.status, StatusCode::SEE_OTHER, "{}", response.body);
    response.header("location").unwrap().to_owned()
}

#[tokio::test]
async fn a_draft_goes_live_when_published() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let edit = create(&app, &cookie, "about-us", false).await;

    let draft = app.get("/about-us", None).await;
    let list = app.get("/admin/pages", Some(&cookie)).await;
    let saved = app
        .post_form(
            &format!("{edit}/save"),
            &page_form(
                "about-us",
                "About us",
                "## Who we are\n\nA **small** team.",
                true,
                1,
            ),
            Some(&cookie),
            true,
        )
        .await;
    let live = app.get("/about-us", None).await;

    assert_eq!(draft.status, StatusCode::NOT_FOUND);
    assert!(list.body.contains("Draft") && list.body.contains("/about-us"));
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    assert_eq!(live.status, StatusCode::OK);
    for text in [
        "<title>About us · KMP.BD</title>",
        "<h2 id=\"who-we-are\">Who we are</h2>",
        "<strong>small</strong>",
        "<link rel=\"canonical\" href=\"http://localhost:3000/about-us\">",
        "Get the app",
    ] {
        assert!(live.body.contains(text), "missing {text}");
    }
}

#[tokio::test]
async fn languages_fall_back_and_the_app_view_is_bare() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    create(&app, &cookie, "about-us", true).await;

    let bangla = app.get("/bn/about-us", None).await;
    let in_app = app.get("/en/about-us?view=app", None).await;
    let unknown_language = app.get("/xx/about-us", None).await;
    let unknown_page = app.get("/nothing-here", None).await;

    assert_eq!(bangla.status, StatusCode::OK);
    // Not translated: the English text, marked as English.
    assert!(bangla.body.contains("<html lang=\"en\""), "{}", bangla.body);
    assert!(bangla.body.contains("Who we are"));
    assert_eq!(in_app.status, StatusCode::OK);
    assert!(in_app.body.contains("Who we are"));
    assert!(
        !in_app.body.contains("Get the app"),
        "no site header in the app"
    );
    assert!(
        !in_app.body.contains("Privacy policy"),
        "no site footer in the app"
    );
    assert_eq!(unknown_language.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown_page.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bad_markdown_and_taken_addresses_stay_in_the_form() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    create(&app, &cookie, "about-us", false).await;

    let script = app
        .post_form(
            "/admin/pages/new",
            &page_form("help", "Help", "Hi\n\n<script>alert(1)</script>", false, 0),
            Some(&cookie),
            true,
        )
        .await;
    let taken = app
        .post_form(
            "/admin/pages/new",
            &page_form("about-us", "Again", "Text", false, 0),
            Some(&cookie),
            true,
        )
        .await;
    let reserved = app
        .post_form(
            "/admin/pages/new",
            &page_form("privacy", "Privacy", "Text", false, 0),
            Some(&cookie),
            true,
        )
        .await;

    assert!(
        script
            .body
            .contains("Line 3: HTML is not allowed; use Markdown.")
    );
    assert!(
        script.body.contains("&lt;script&gt;"),
        "the text is kept, escaped"
    );
    assert!(taken.body.contains("Another page uses this address."));
    assert!(reserved.body.contains("This address is used by the site."));
}

#[tokio::test]
async fn a_stale_save_keeps_the_admins_text() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let edit = create(&app, &cookie, "about-us", false).await;
    let first = page_form("about-us", "First", "One", false, 1);
    app.post_form(&format!("{edit}/save"), &first, Some(&cookie), true)
        .await;

    // Still based on revision 1, which is now 2.
    let second = page_form("about-us", "Second", "My long edit", false, 1);
    let refused = app
        .post_form(&format!("{edit}/save"), &second, Some(&cookie), true)
        .await;

    assert!(refused.body.contains("Someone else saved this page"));
    assert!(refused.body.contains("My long edit"));
}

#[tokio::test]
async fn the_preview_renders_safely() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let preview = app
        .post_form(
            "/admin/pages/preview",
            &page_form(
                "x",
                "Hello",
                "## Part\n\n<img src=x onerror=alert(1)>",
                false,
                0,
            ),
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(preview.status, StatusCode::OK);
    assert!(preview.body.contains("<h2 id=\"part\">Part</h2>"));
    assert!(!preview.body.contains("<img"), "{}", preview.body);
    assert!(preview.body.contains("HTML is not allowed"));
}

#[tokio::test]
async fn viewers_can_read_but_not_change() {
    let app = TestApp::new().await;
    let owner = app.sign_in().await;
    let edit = create(&app, &owner, "about-us", false).await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;

    let list = app.get("/admin/pages", Some(&viewer)).await;
    let page = app.get(&edit, Some(&viewer)).await;
    let new = app.get("/admin/pages/new", Some(&viewer)).await;
    let save = app
        .post_form(
            &format!("{edit}/save"),
            &page_form("about-us", "Hacked", "x", true, 1),
            Some(&viewer),
            true,
        )
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("New page"));
    assert!(page.body.contains("<fieldset disabled"), "read-only form");
    assert!(!page.body.contains("Delete page"));
    assert_eq!(new.status, StatusCode::FORBIDDEN);
    assert_eq!(save.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_app_reads_a_page_with_caching() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    create(&app, &cookie, "about-us", true).await;
    create(&app, &cookie, "draft-page", false).await;

    let bangla = app
        .api(Method::GET, "/api/v1/pages/about-us?locale=bn", None, None)
        .await;
    let tag = bangla.header("etag").unwrap().to_owned();
    let again = app
        .send(
            Request::builder()
                .uri("/api/v1/pages/about-us?locale=bn")
                .header(header::IF_NONE_MATCH, &tag)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    let draft = app
        .api(Method::GET, "/api/v1/pages/draft-page", None, None)
        .await;

    assert_eq!(bangla.status, StatusCode::OK);
    assert_eq!(bangla.header("cache-control"), Some("public, max-age=300"));
    let data = &bangla.json()["data"];
    assert_eq!(data["locale"], "en");
    assert_eq!(data["fallback"], true);
    assert_eq!(data["title"], "About us");
    assert!(
        data["bodyMd"]
            .as_str()
            .unwrap()
            .starts_with("## Who we are")
    );
    assert!(
        data["bodyHtml"]
            .as_str()
            .unwrap()
            .contains("<strong>small</strong>")
    );
    assert_eq!(data["url"], "http://localhost:3000/about-us");
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(draft.status, StatusCode::NOT_FOUND);
    assert_eq!(draft.json()["error"]["code"], "not_found");
}

#[tokio::test]
async fn published_pages_are_in_the_sitemap() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    create(&app, &cookie, "about-us", true).await;
    create(&app, &cookie, "draft-page", false).await;

    let sitemap = app.get("/sitemap.xml", None).await;

    assert!(
        sitemap
            .body
            .contains("<loc>http://localhost:3000/about-us</loc>")
    );
    assert!(!sitemap.body.contains("draft-page"));
    assert!(
        !sitemap.body.contains("/bn/about-us"),
        "not written in Bangla"
    );
}
