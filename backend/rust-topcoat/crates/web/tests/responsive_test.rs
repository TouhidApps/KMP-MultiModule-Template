//! Guards for the phone layout. The look is checked by eye; these tests keep
//! the markup that makes it work from being removed by accident.

mod common;

use app_domain::auth::AdminStatus;
use common::TestApp;
use http::StatusCode;

#[tokio::test]
async fn signed_in_pages_have_a_phone_menu_with_every_section_and_sign_out() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin", Some(&cookie)).await;

    assert_eq!(page.status, StatusCode::OK);
    let start = page.body.find("data-mobile-menu").expect("phone menu");
    let menu = &page.body[start..];
    // The phone menu holds its own <details> groups, so it ends where the
    // desktop sidebar starts.
    let menu = &menu[..menu.find("<aside").expect("the sidebar follows the menu")];
    for link in [
        "href=\"/admin\"",
        "/admin/users",
        "/admin/audit-logs",
        "/admin/app-status",
        "/admin/admins",
        "/auth/logout",
    ] {
        assert!(menu.contains(link), "phone menu misses {link}");
    }
}

#[tokio::test]
async fn tables_scroll_sideways_and_keep_actions_on_phones() {
    let app = TestApp::new().await;
    app.fakes
        .add_admin("new@example.com", AdminStatus::Pending)
        .await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/admins", Some(&cookie)).await;

    assert!(
        page.body.contains("overflow-x-auto"),
        "table can scroll sideways"
    );
    assert!(
        page.body.contains("hidden md:table-cell"),
        "secondary columns hide on phones"
    );
    assert!(page.body.contains("Approve"), "the action stays in the row");
}

#[tokio::test]
async fn inputs_use_16px_text_on_phones_so_ios_does_not_zoom() {
    let app = TestApp::new().await;

    let page = app.get("/auth/login", None).await;

    assert!(page.body.contains("text-base sm:text-sm"));
    assert!(page.body.contains("width=device-width, initial-scale=1"));
}
