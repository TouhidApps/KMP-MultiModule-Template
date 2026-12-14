//! Roles and permissions through the real router: the role editor, the
//! per-section guards, the sidebar and changing an admin's role.

mod common;

use app_domain::access::BuiltinRole;
use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

#[tokio::test]
async fn the_owner_sees_the_built_in_roles() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app.get("/admin/roles", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::OK);
    for name in ["Owner", "Admin", "Viewer", "Every permission"] {
        assert!(response.body.contains(name), "missing {name}");
    }
    assert!(
        response.body.contains(r#"href="/admin/roles""#),
        "sidebar link"
    );
}

#[tokio::test]
async fn creating_a_role_redirects_to_the_list() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let created = app
        .post_form(
            "/admin/roles/new",
            "name=Support&description=Answers+users&permissions=users.manage",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(created.header("hx-redirect"), Some("/admin/roles"));
    let list = app.get("/admin/roles", Some(&cookie)).await;
    assert!(list.body.contains("Support"));
    assert!(list.body.contains("2 permissions"), "manage implies view");
}

#[tokio::test]
async fn an_invalid_role_shows_the_errors_in_the_form() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let response = app
        .post_form(
            "/admin/roles/new",
            "name=&permissions=users.view",
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(response.status, StatusCode::OK);
    assert!(response.body.contains("Enter a name."));
    assert!(response.body.contains("checked"), "keeps the ticked boxes");
    assert!(!response.body.contains("<html"), "a fragment, not a page");
}

#[tokio::test]
async fn the_owner_role_is_read_only_and_built_ins_cannot_be_deleted() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let owner_url = format!("/admin/roles/{}", BuiltinRole::Owner.id());

    let page = app.get(&owner_url, Some(&cookie)).await;
    let delete = app
        .post_form(
            &format!("/admin/roles/{}/delete", BuiltinRole::Viewer.id()),
            "",
            Some(&cookie),
            true,
        )
        .await;

    assert!(page.body.contains("always has every permission"));
    assert!(!page.body.contains("Save role"));
    assert_eq!(delete.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn viewers_cannot_open_the_role_editor() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let roles = app.get("/admin/roles", Some(&cookie)).await;
    let users = app.get("/admin/users", Some(&cookie)).await;

    assert_eq!(roles.status, StatusCode::FORBIDDEN);
    assert_eq!(users.status, StatusCode::OK);
    assert!(
        !users.body.contains(r#"href="/admin/roles""#),
        "no sidebar link"
    );
}

#[tokio::test]
async fn each_section_needs_its_view_permission() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("auditor@example.com", &["audit.view"])
        .await;
    let cookie = app.sign_in_as("auditor@example.com").await;

    let users = app.get("/admin/users", Some(&cookie)).await;
    let users_rows = app.htmx_get("/admin/users/rows", Some(&cookie)).await;
    let audit = app.get("/admin/audit-logs", Some(&cookie)).await;
    let dashboard = app.get("/admin", Some(&cookie)).await;

    assert_eq!(users.status, StatusCode::FORBIDDEN);
    assert_eq!(users_rows.status, StatusCode::FORBIDDEN);
    assert_eq!(audit.status, StatusCode::OK);
    assert!(!dashboard.body.contains("Total users"));
    assert!(dashboard.body.contains("Recent activity"));
    assert!(!dashboard.body.contains(r#"href="/admin/users""#));
}

#[tokio::test]
async fn the_owner_changes_an_admins_role() {
    let app = TestApp::new().await;
    let viewer = app.add_viewer().await;
    let cookie = app.sign_in().await;

    let page = app.get("/admin/admins", Some(&cookie)).await;
    let response = app
        .post_form(
            &format!("/admin/admins/{}/role", viewer.id),
            &format!("role_id={}", BuiltinRole::Admin.id()),
            Some(&cookie),
            true,
        )
        .await;

    assert!(page.body.contains(r#"name="role_id""#), "role picker");
    assert_eq!(response.status, StatusCode::OK);
    assert!(
        response
            .body
            .contains(&format!(r#"value="{}" selected"#, BuiltinRole::Admin.id()))
    );
}

#[tokio::test]
async fn admins_cannot_promote_anyone_to_owner() {
    let app = TestApp::new().await;
    let admin_role = app.fakes.roles.get(BuiltinRole::Admin.id());
    app.add_admin("admin@example.com", admin_role).await;
    let viewer = app.add_viewer().await;
    let cookie = app.sign_in_as("admin@example.com").await;

    let response = app
        .post_form(
            &format!("/admin/admins/{}/role", viewer.id),
            &format!("role_id={}", BuiltinRole::Owner.id()),
            Some(&cookie),
            true,
        )
        .await;
    let page = app.get("/admin/admins", Some(&cookie)).await;

    assert_eq!(response.status, StatusCode::FORBIDDEN);
    assert!(
        !page
            .body
            .contains(&format!(r#"value="{}""#, BuiltinRole::Owner.id())),
        "owner is not offered"
    );
}

#[tokio::test]
async fn the_sidebar_groups_links_and_hides_empty_sections() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("auditor@example.com", &["audit.view"])
        .await;
    let owner = app.sign_in().await;
    let auditor = app.sign_in_as("auditor@example.com").await;

    let full = app.get("/admin", Some(&owner)).await;
    let limited = app.get("/admin", Some(&auditor)).await;

    for heading in ["People", "Monitoring", "Administration"] {
        assert!(full.body.contains(heading), "owner sees {heading}");
    }
    assert!(limited.body.contains("Monitoring"));
    assert!(
        !limited.body.contains("Administration"),
        "empty section hidden"
    );
}
