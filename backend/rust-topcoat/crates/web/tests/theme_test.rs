//! System / Light / Dark for the admin panel and the website
//! (docs/features/web-theme.md).

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};

use common::{TestApp, TestResponse};
use http::{Method, Request, header};
use topcoat::router::Body;

const DARK: &str = "__Host-theme=dark";
const LIGHT: &str = "__Host-theme=light";

async fn choose(app: &TestApp, form: &str, headers: &[(&str, &str)]) -> TestResponse {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("http://localhost/theme")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    app.send(builder.body(Body::from(form.to_owned())).unwrap())
        .await
}

fn set_cookie(response: &TestResponse) -> String {
    response
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .find(|value| value.starts_with("__Host-theme="))
        .unwrap_or_default()
}

#[tokio::test]
async fn choosing_a_theme_keeps_it_and_goes_back() {
    let app = TestApp::new().await;

    let response = choose(&app, "theme=dark&back=%2Fadmin%2Fpush", &[]).await;

    assert_eq!(response.status, 303);
    assert_eq!(response.header("location"), Some("/admin/push"));
    let cookie = set_cookie(&response);
    assert!(cookie.starts_with("__Host-theme=dark;"), "{cookie}");
    assert!(cookie.contains("Max-Age=31536000"), "a year: {cookie}");
    assert!(
        cookie.contains("Path=/") && cookie.contains("Secure"),
        "{cookie}"
    );
}

#[tokio::test]
async fn choosing_system_and_bad_input() {
    let app = TestApp::new().await;

    let system = choose(&app, "theme=system&back=https%3A%2F%2Fevil.example", &[]).await;
    assert_eq!(system.header("location"), Some("/"), "never another site");
    assert!(set_cookie(&system).starts_with("__Host-theme=system;"));

    assert_eq!(choose(&app, "theme=purple&back=%2F", &[]).await.status, 400);
    let cross_site = choose(
        &app,
        "theme=dark&back=%2F",
        &[("sec-fetch-site", "cross-site")],
    )
    .await;
    assert_eq!(
        cross_site.status, 403,
        "no other site chooses for a visitor"
    );
}

#[tokio::test]
async fn pages_are_drawn_in_the_chosen_theme() {
    let app = TestApp::new().await;
    let admin = app.sign_in().await;

    for path in ["/", "/bn", "/faq", "/auth/login"] {
        let system = app.get(path, None).await;
        assert!(
            system.body.contains(r#"data-theme="system""#),
            "{path}: System by default"
        );
        let dark = app.get(path, Some(DARK)).await;
        assert!(dark.body.contains(r#"data-theme="dark""#), "{path}");
        let light = app.get(path, Some(LIGHT)).await;
        assert!(light.body.contains(r#"data-theme="light""#), "{path}");
    }
    let page = app.get("/admin", Some(&format!("{admin}; {DARK}"))).await;
    assert!(page.body.contains(r#"data-theme="dark""#));
    let unknown = app.get("/", Some("__Host-theme=purple")).await;
    assert!(unknown.body.contains(r#"data-theme="system""#));
}

#[tokio::test]
async fn the_landing_page_in_memory_is_kept_per_theme() {
    let app = TestApp::new().await;

    let dark = app.get("/", Some(DARK)).await;
    let system = app.get("/", None).await;
    let dark_again = app.get("/", Some(DARK)).await;

    assert!(dark.body.contains(r#"data-theme="dark""#));
    assert!(
        system.body.contains(r#"data-theme="system""#),
        "not the dark copy"
    );
    assert_eq!(dark.header("etag"), dark_again.header("etag"));
    assert_ne!(dark.header("etag"), system.header("etag"));
}

#[tokio::test]
async fn every_screen_has_the_switch_with_the_current_choice_pressed() {
    let app = TestApp::new().await;
    let admin = app.sign_in().await;

    let page = app.get("/admin", Some(&format!("{admin}; {DARK}"))).await;
    assert!(page.body.contains(r#"action="/theme""#));
    assert!(
        page.body.contains(r#"hx-boost="false""#),
        "a full load redraws <html>"
    );
    assert!(page.body.contains(r#"name="back" value="/admin""#));
    assert!(
        page.body.contains(r#"value="dark" aria-pressed="true""#),
        "{}",
        page.body
    );
    assert!(page.body.contains(r#"value="light" aria-pressed="false""#));

    let site = app.get("/bn", None).await;
    assert!(site.body.contains(r#"action="/theme""#));
    assert!(site.body.contains(r#"value="system" aria-pressed="true""#));
    assert!(site.body.contains("থিম"), "Bangla labels on /bn");

    let login = app.get("/auth/login", None).await;
    assert!(login.body.contains(r#"action="/theme""#));
}

#[tokio::test]
async fn the_stylesheet_has_both_palettes() {
    let app = TestApp::new().await;
    let page = app.get("/auth/login", None).await;
    let start = page
        .body
        .find("/static/app.css")
        .expect("the stylesheet link");
    let href = &page.body[start..start + page.body[start..].find('"').unwrap()];

    let css = app.get(href, None).await.body;

    assert!(
        css.contains(r#"[data-theme="dark"]"#) || css.contains("[data-theme=dark]"),
        "dark on request"
    );
    assert!(
        css.contains("prefers-color-scheme:dark") || css.contains("prefers-color-scheme: dark"),
        "System follows the device"
    );
    assert!(
        css.contains(".theme-fixed"),
        "panels that keep their colours"
    );
    assert!(css.contains("--color-slate-50"), "the palette is redefined");
}

/// Colour utilities in the Rust sources: `(utility, palette, shade)`.
fn colour_classes() -> BTreeMap<String, BTreeSet<String>> {
    let utilities = "bg|text|border|border-[trblxy]|ring|ring-offset|divide|from|via|to|fill|stroke|outline|placeholder|accent|shadow|decoration|caret";
    let class = regex_lite(utilities);
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = fs::read_to_string(&path).unwrap();
                for token in text.split(|c: char| c.is_whitespace() || "\"'`(),".contains(c)) {
                    let bare = token.rsplit(':').next().unwrap_or(token);
                    if let Some(colour) = class(bare) {
                        found
                            .entry(colour)
                            .or_default()
                            .insert(path.display().to_string());
                    }
                }
            }
        }
    }
    found
}

/// `bg-slate-200/50` → `slate-200`; `bg-white` → `white`; not a colour → None.
fn regex_lite(utilities: &str) -> impl Fn(&str) -> Option<String> + '_ {
    move |token: &str| {
        let token = token.split('/').next().unwrap_or(token);
        for utility in utilities.split('|') {
            let prefixes: Vec<String> = if utility.contains('[') {
                "trblxy"
                    .chars()
                    .map(|side| format!("border-{side}-"))
                    .collect()
            } else {
                vec![format!("{utility}-")]
            };
            for prefix in prefixes {
                let Some(rest) = token.strip_prefix(&prefix) else {
                    continue;
                };
                if rest.starts_with('[')
                    && (rest.contains('#') || rest.contains("rgb") || rest.contains("oklch"))
                {
                    return Some(rest.to_owned());
                }
                let mut parts = rest.rsplitn(2, '-');
                let (last, first) = (parts.next()?, parts.next());
                match first {
                    Some(palette)
                        if last.len() >= 2
                            && last.chars().all(|c| c.is_ascii_digit())
                            && palette.chars().all(|c| c.is_ascii_lowercase()) =>
                    {
                        return Some(format!("{palette}-{last}"));
                    }
                    None if ["white", "black"].contains(&last) => return Some(last.to_owned()),
                    _ => {}
                }
            }
        }
        None
    }
}

#[test]
fn new_ui_can_only_use_colours_the_theme_redefines() {
    let theme =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("styles/theme.css")).unwrap();
    let mut problems = Vec::new();
    for (colour, files) in colour_classes() {
        let defined = theme.contains(&format!("--color-{colour}:"));
        if !defined {
            problems.push(format!("{colour} (in {})", files.iter().next().unwrap()));
        }
    }
    assert!(
        problems.is_empty(),
        "colours with no dark version; use slate, brand, rose, amber, emerald or white, \
         or add the shade to styles/theme.css: {problems:#?}"
    );
}

#[test]
fn the_colour_scan_sees_what_it_should() {
    let class = regex_lite("bg|text|border|ring");
    assert_eq!(class("bg-slate-200").as_deref(), Some("slate-200"));
    assert_eq!(class("bg-white/90").as_deref(), Some("white"));
    assert_eq!(class("text-rose-700").as_deref(), Some("rose-700"));
    assert_eq!(class("bg-[#123456]").as_deref(), Some("[#123456]"));
    assert_eq!(class("text-sm"), None);
    assert_eq!(class("border-2"), None);
    assert_eq!(class("bg-gradient-to-br"), None);
    assert!(colour_classes().contains_key("slate-900"));
}
