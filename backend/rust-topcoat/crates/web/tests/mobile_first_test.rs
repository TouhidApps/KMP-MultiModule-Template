//! Mobile-first rules for every page (see `src/ui/mod.rs`):
//!
//! 1. Unprefixed classes style phones; `sm:` / `md:` / `lg:` add larger screens.
//!    Desktop-first `max-*:` variants are not allowed.
//! 2. Tap targets are at least 44px tall on phones.

mod common;

use std::{fs, path::Path};

use app_domain::auth::AdminStatus;
use common::TestApp;

fn rust_sources(dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("read src") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            rust_sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = fs::read_to_string(&path).expect("read file");
            found.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn no_desktop_first_breakpoints_in_the_source() {
    let mut files = Vec::new();
    rust_sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 10, "found the web sources");

    for (path, text) in files {
        for variant in ["max-sm:", "max-md:", "max-lg:", "max-xl:", "max-2xl:"] {
            assert!(
                !text.contains(variant),
                "{path} uses `{variant}`: style phones first, then add `sm:`/`md:`/`lg:`"
            );
        }
    }
}

#[tokio::test]
async fn form_controls_are_44px_tap_targets_on_phones() {
    let app = TestApp::new().await;

    let page = app.get("/auth/login", None).await;

    assert!(
        page.body.contains("py-2.5 sm:py-2"),
        "inputs: 24px line + 20px padding"
    );
    assert!(
        page.body.contains("py-3 sm:py-2"),
        "buttons: 20px line + 24px padding"
    );
}

#[tokio::test]
async fn row_actions_and_detail_rows_suit_phones() {
    let app = TestApp::new().await;
    app.fakes
        .add_admin("new@example.com", AdminStatus::Pending)
        .await;
    let user = app.fakes.add_user("ada@example.com", Some("Ada"));
    let cookie = app.sign_in().await;

    let admins = app.get("/admin/admins", Some(&cookie)).await;
    assert!(
        admins
            .body
            .contains("py-3 text-sm font-semibold sm:py-2 sm:text-xs")
    );

    let detail = app
        .get(&format!("/admin/users/{}", user.id), Some(&cookie))
        .await;
    assert!(
        detail.body.contains("sm:grid-cols-3"),
        "label beside value from sm up"
    );
    assert!(
        !detail.body.contains("grid grid-cols-3"),
        "stacked on phones"
    );
}

#[tokio::test]
async fn the_desktop_sidebar_menu_scrolls_on_its_own() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin", Some(&cookie)).await;

    let start = page.body.find("<aside").expect("the desktop sidebar");
    let aside = &page.body[start..start + page.body[start..].find("</aside>").unwrap()];
    assert!(
        aside.contains("lg:flex lg:flex-col"),
        "the sidebar is a column as tall as the window: {aside:.200}"
    );
    assert!(
        aside.contains("min-h-0 flex-1 overflow-y-auto"),
        "the menu under the logo scrolls when it is taller than the window"
    );
}

#[tokio::test]
async fn the_sidebar_keeps_its_scroll_position_between_pages() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin", Some(&cookie)).await;
    let start = page.body.find("<aside").expect("the desktop sidebar");
    let aside = &page.body[start..start + page.body[start..].find("</aside>").unwrap()];
    assert!(
        aside.contains("data-sidebar-scroll"),
        "the script finds the menu by this"
    );
    assert!(
        aside.contains(r#"id="admin-sidebar""#) && aside.contains(r#"hx-preserve="true""#),
        "htmx keeps the sidebar element between pages instead of redrawing it"
    );

    let at = page
        .body
        .find("/static/admin.js?v=")
        .expect("admin pages load admin.js");
    let src = &page.body[at..at + page.body[at..].find('"').unwrap()];
    let script = app.get(src, None).await;
    assert_eq!(script.status, 200);
    assert!(
        script
            .header("content-type")
            .unwrap()
            .starts_with("text/javascript")
    );
    for needed in [
        "data-sidebar-scroll",
        "admin-sidebar",
        "serverResponse",
        "data-nav-section",
        "data-account-menu",
        "htmx:beforeSwap",
        "htmx:afterSwap",
        "sessionStorage",
        "aria-current",
    ] {
        assert!(script.body.contains(needed), "admin.js uses {needed}");
    }

    let public = app.get("/", None).await;
    assert!(
        !public.body.contains("admin.js"),
        "public pages stay free of JavaScript"
    );
}

/// The sidebar between `<aside` and `</aside>`.
fn sidebar(body: &str) -> &str {
    let start = body.find("<aside").expect("the desktop sidebar");
    &body[start..start + body[start..].find("</aside>").unwrap()]
}

#[tokio::test]
async fn sidebar_sections_are_main_menus_that_open_their_sub_items() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/devices", Some(&cookie)).await;
    let aside = sidebar(&page.body);

    // Dashboard has no section: a plain link, not inside a group.
    let dashboard = aside.find(r#"href="/admin""#).expect("the dashboard link");
    assert!(
        !aside[..dashboard].contains("<details"),
        "Dashboard stays a link above the groups"
    );

    for key in [
        "people",
        "content",
        "engagement",
        "support",
        "monitoring",
        "administration",
    ] {
        let marker = format!(r#"data-nav-section="{key}""#);
        let at = aside
            .find(&marker)
            .unwrap_or_else(|| panic!("a group for {key}"));
        let tag_start = aside[..at].rfind('<').unwrap();
        let tag = &aside[tag_start..at + aside[at..].find('>').unwrap()];
        assert!(tag.starts_with("<details"), "{key} opens and closes: {tag}");
        let open = tag.contains(" open");
        assert_eq!(
            open,
            key == "people",
            "only the current page's section starts open ({key})"
        );
    }
    assert!(
        aside.contains("<summary"),
        "each heading is the button that opens it"
    );

    // The current page's link is inside the open People group.
    let people = aside.find(r#"data-nav-section="people""#).unwrap();
    let devices = aside.find(r#"aria-current="page""#).unwrap();
    let content = aside.find(r#"data-nav-section="content""#).unwrap();
    assert!(
        people < devices && devices < content,
        "Devices sits under People"
    );

    // On the dashboard every group starts closed.
    let dash = app.get("/admin", Some(&cookie)).await;
    assert!(!sidebar(&dash.body).contains("<details open"));
    assert!(!sidebar(&dash.body).contains(r#"open="""#));

    // The phone menu uses the same groups.
    let mobile = &page.body[..page.body.find("<aside").unwrap()];
    assert!(mobile.contains(r#"data-nav-section="monitoring""#));
}

#[tokio::test]
async fn the_top_bar_keeps_profile_theme_and_sign_out_in_one_account_menu() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/devices", Some(&cookie)).await;
    let after_sidebar = &page.body[page.body.find("</aside>").expect("the sidebar")..];
    let bar = &after_sidebar[..after_sidebar.find("<main").expect("the page content")];

    let start = bar
        .find("data-account-menu")
        .expect("an account menu in the top bar");
    let opener = &bar[bar[..start].rfind('<').unwrap()..];
    assert!(opener.starts_with("<details"), "it opens and closes");
    assert!(
        !opener[..opener.find('>').unwrap()].contains("open"),
        "it starts closed"
    );
    let menu = &bar[start..start + bar[start..].find("</details>").unwrap()];

    assert!(menu.contains("<summary"), "the button that opens it");
    assert!(menu.contains("owner@example.com"), "who is signed in");
    assert!(menu.contains(r#"href="/admin/profile""#), "My profile");
    assert!(menu.contains(r#"action="/auth/logout""#), "Sign out");
    assert!(menu.contains(r#"action="/theme""#), "the theme switch");
    assert!(
        menu.contains(r#"role="menu""#) || menu.contains("aria-label"),
        "the panel is labelled"
    );

    let outside = bar.replace(menu, "");
    assert!(
        !outside.contains(r#"action="/auth/logout""#),
        "no sign-out button outside the menu"
    );
    assert!(
        !outside.contains(r#"action="/theme""#),
        "no theme switch outside the menu"
    );
}
