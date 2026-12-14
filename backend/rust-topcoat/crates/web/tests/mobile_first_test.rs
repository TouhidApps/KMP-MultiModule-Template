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
