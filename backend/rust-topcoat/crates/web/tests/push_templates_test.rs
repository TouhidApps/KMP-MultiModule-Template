//! Push templates (roadmap 3.2): written, used for new pushes, saved from a
//! push, edited and deleted in the admin.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_owned(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// A template form opening a notice when tapped.
fn template_form(name: &str, revision: u32) -> String {
    format!(
        "name={}&{}={}&{}={}&action=deeplink&screen=notice_details&param=42&revision={revision}",
        encode(name),
        encode("title[en]"),
        encode("Eid offer"),
        encode("body[en]"),
        encode("Half price today."),
    )
}

fn last_segment(url: &str) -> &str {
    url.rsplit('/').next().unwrap()
}

#[tokio::test]
async fn templates_start_pushes_and_count_their_uses() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/push/templates/new",
            "name=&action=web_url&url=http%3A%2F%2Fx.com&revision=1",
            Some(&cookie),
            true,
        )
        .await;
    let created = app
        .post_form(
            "/admin/push/templates/new",
            &template_form("Eid offer", 1),
            Some(&cookie),
            true,
        )
        .await;
    let url = created.header("hx-redirect").expect("created").to_owned();
    let id = last_segment(&url).to_owned();
    let taken = app
        .post_form(
            "/admin/push/templates/new",
            &template_form("EID OFFER", 1),
            Some(&cookie),
            true,
        )
        .await;
    let list = app.get("/admin/push/templates", Some(&cookie)).await;
    let new_push = app
        .get(&format!("/admin/push/new?template={id}"), Some(&cookie))
        .await;
    let push = app
        .post_form(
            "/admin/push/new",
            &format!(
                "{}&template={id}",
                template_form("", 0).replace("revision=0", "revision=1")
            ),
            Some(&cookie),
            true,
        )
        .await;
    let template_page = app.get(&url, Some(&cookie)).await;

    assert!(
        refused.body.contains("Give the template a name."),
        "{}",
        refused.body
    );
    assert!(refused.body.contains("Enter an https:// address."));
    assert!(
        taken
            .body
            .contains("A template with this name already exists."),
        "{}",
        taken.body
    );
    assert!(list.body.contains("Eid offer"));
    assert!(list.body.contains("Opens One notice (42)"), "{}", list.body);
    assert!(
        new_push.body.contains(r#"value="Eid offer""#),
        "{}",
        new_push.body
    );
    assert!(
        new_push
            .body
            .contains(&format!(r#"name="template" value="{id}""#))
    );
    assert!(push.header("hx-redirect").is_some(), "{}", push.body);
    assert!(
        template_page.body.contains("Used once"),
        "{}",
        template_page.body
    );
}

#[tokio::test]
async fn templates_are_edited_saved_from_pushes_and_deleted() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let created = app
        .post_form(
            "/admin/push/templates/new",
            &template_form("Eid offer", 1),
            Some(&cookie),
            true,
        )
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();
    let push = app
        .post_form(
            "/admin/push/new",
            &template_form("", 1),
            Some(&cookie),
            true,
        )
        .await;
    let push_url = push.header("hx-redirect").unwrap().to_owned();

    let renamed = app
        .post_form(
            &format!("{url}/save"),
            &template_form("Eid sale", 1),
            Some(&cookie),
            true,
        )
        .await;
    let stale = app
        .post_form(
            &format!("{url}/save"),
            &template_form("Eid", 1),
            Some(&cookie),
            true,
        )
        .await;
    let push_page = app.get(&push_url, Some(&cookie)).await;
    let name_taken = app
        .post_form(
            &format!("{push_url}/template"),
            "name=eid+sale",
            Some(&cookie),
            true,
        )
        .await;
    let saved = app
        .post_form(
            &format!("{push_url}/template"),
            "name=From+a+push",
            Some(&cookie),
            true,
        )
        .await;
    let deleted = app
        .post_form(&format!("{url}/delete"), "", Some(&cookie), true)
        .await;
    let list = app.get("/admin/push/templates", Some(&cookie)).await;
    let audit = app.get("/admin/audit-logs", Some(&cookie)).await;

    assert!(renamed.header("hx-redirect").is_some(), "{}", renamed.body);
    assert!(
        stale.body.contains("Someone else saved this template"),
        "{}",
        stale.body
    );
    assert!(push_page.body.contains("Save as a template"));
    assert!(
        name_taken.body.contains("already exists"),
        "{}",
        name_taken.body
    );
    assert!(
        saved
            .header("hx-redirect")
            .is_some_and(|to| to.starts_with("/admin/push/templates/")),
        "{}",
        saved.body
    );
    assert!(deleted.header("hx-redirect").is_some());
    assert!(list.body.contains("From a push"));
    assert!(!list.body.contains("Eid sale"));
    assert!(audit.body.contains("Deleted a push template"));
}

#[tokio::test]
async fn viewers_read_templates_but_cannot_change_them() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let created = app
        .post_form(
            "/admin/push/templates/new",
            &template_form("Eid offer", 1),
            Some(&cookie),
            true,
        )
        .await;
    let url = created.header("hx-redirect").unwrap().to_owned();
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;

    let list = app.get("/admin/push/templates", Some(&viewer)).await;
    let page = app.get(&url, Some(&viewer)).await;
    let new_page = app.get("/admin/push/templates/new", Some(&viewer)).await;
    let save = app
        .post_form(
            &format!("{url}/save"),
            &template_form("Mine", 1),
            Some(&viewer),
            true,
        )
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("New template"));
    assert!(!list.body.contains("Use for a new push"));
    assert!(page.body.contains("disabled"), "read-only form");
    assert!(!page.body.contains("Delete template"));
    assert_eq!(new_page.status, StatusCode::FORBIDDEN);
    assert_eq!(save.status, StatusCode::FORBIDDEN);
}
