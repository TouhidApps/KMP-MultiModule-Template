//! Versioned Privacy policy and Terms (roadmap 2.1, part 2): the admin
//! flow, the website and the app's consent API.

mod common;

use app_core::clock::Clock;
use app_core::locale::Localized;
use app_domain::{
    auth::AdminStatus,
    legal::{DraftInput, LegalDocType, LegalVersion, PublishInput},
};
use chrono::Duration;
use common::{TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};
use serde_json::json;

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

/// Publishes the next version of the Terms through the service.
async fn publish_terms(
    app: &TestApp,
    body: &str,
    summary: &str,
    publish: PublishInput,
) -> LegalVersion {
    let owner = app
        .fakes
        .add_admin(
            &format!("{}@example.com", uuid::Uuid::now_v7()),
            AdminStatus::Active,
        )
        .await
        .actor();
    let legal = app.fakes.legal_service();
    let draft = legal
        .create_draft(&owner, LegalDocType::Terms)
        .await
        .unwrap();
    legal
        .publish(
            &owner,
            draft.id,
            draft.revision,
            DraftInput {
                title: Localized::new().with("en", "Terms of service"),
                body: Localized::new().with("en", body),
                change_summary: Localized::new().with("en", summary),
            },
            publish,
        )
        .await
        .unwrap()
}

fn at_once(requires_acceptance: bool) -> PublishInput {
    PublishInput {
        effective_at: None,
        requires_acceptance,
    }
}

/// An app user's access token.
async fn app_user(app: &TestApp) -> String {
    let body = json!({"email": "ada@example.com", "password": "app password 1"});
    let response = app
        .api(Method::POST, "/api/v1/auth/register", Some(&body), None)
        .await;
    assert_eq!(response.status, StatusCode::CREATED);
    response.json()["data"]["accessToken"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn before_publishing_the_site_shows_template_text_and_the_api_nothing() {
    let app = TestApp::new().await;
    let token = app_user(&app).await;

    let page = app.get("/privacy", None).await;
    let api = app
        .api(Method::GET, "/api/v1/legal/privacy", None, None)
        .await;
    let unknown = app
        .api(Method::GET, "/api/v1/legal/cookies", None, None)
        .await;
    let status = app
        .api(Method::GET, "/api/v1/legal/status", None, Some(&token))
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Template text, shown in UAT only"));
    assert_eq!(api.status, StatusCode::NOT_FOUND);
    assert_eq!(api.json()["error"]["code"], "legal_not_published");
    assert_eq!(unknown.json()["error"]["code"], "not_found");
    assert_eq!(status.json()["data"]["items"], json!([]));
}

#[tokio::test]
async fn an_admin_fills_in_the_template_and_publishes() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let started = app
        .post_form(
            "/admin/legal/drafts",
            "doc_type=terms",
            Some(&cookie),
            false,
        )
        .await;
    let draft_url = started.header("location").unwrap().to_owned();
    let draft_page = app.get(&draft_url, Some(&cookie)).await;
    let template = app
        .fakes
        .legal_service()
        .document(LegalDocType::Terms)
        .await
        .unwrap();
    let template_body = template.draft.unwrap().body.exact("en").unwrap().to_owned();
    let form = |body: &str, revision: u32| {
        format!(
            "{}={}&{}={}&revision={revision}&effective_at=",
            encode("title[en]"),
            encode("Terms of service"),
            encode("body[en]"),
            encode(body)
        )
    };
    let refused = app
        .post_form(
            &format!("{draft_url}/publish"),
            &form(&template_body, 1),
            Some(&cookie),
            true,
        )
        .await;
    let saved = app
        .post_form(
            &format!("{draft_url}/save"),
            &form("## Rules\n\nBe kind.", 1),
            Some(&cookie),
            true,
        )
        .await;
    let published = app
        .post_form(
            &format!("{draft_url}/publish"),
            &form("## Rules\n\nBe kind.", 2),
            Some(&cookie),
            true,
        )
        .await;
    let site = app.get("/terms", None).await;
    let list = app.get("/admin/legal", Some(&cookie)).await;

    assert_eq!(started.status, StatusCode::SEE_OTHER);
    assert!(
        draft_page.body.contains("{{APP_NAME}}"),
        "starts from the template"
    );
    assert!(draft_page.body.contains("Publish version 1"));
    assert!(refused.body.contains("Replace these before publishing"));
    assert!(saved.body.contains("Saved."));
    assert_eq!(published.header("hx-redirect"), Some("/admin/legal"));
    assert!(site.body.contains("Be kind."));
    assert!(site.body.contains("Version 1 · in effect from"));
    assert!(!site.body.contains("Template text"));
    assert!(list.body.contains("Version 1 in effect"));
    assert!(list.body.contains("Users must accept"));
}

#[tokio::test]
async fn the_app_asks_users_to_accept_and_again_after_a_change() {
    let app = TestApp::new().await;
    let token = app_user(&app).await;
    let v1 = publish_terms(&app, "Be kind.", "", at_once(true)).await;

    let before = app
        .api(
            Method::GET,
            "/api/v1/legal/status?locale=bn",
            None,
            Some(&token),
        )
        .await;
    let accept = |ids: Vec<String>| json!({"versionIds": ids, "source": "signup", "locale": "bn", "platform": "android", "appBuild": 15});
    let accepted = app
        .api(
            Method::POST,
            "/api/v1/legal/acceptances",
            Some(&accept(vec![v1.id.to_string()])),
            Some(&token),
        )
        .await;
    let after = app
        .api(Method::GET, "/api/v1/legal/status", None, Some(&token))
        .await;
    let v2 = publish_terms(&app, "Be kind. No spam.", "No spam allowed.", at_once(true)).await;
    let changed = app
        .api(Method::GET, "/api/v1/legal/status", None, Some(&token))
        .await;
    let stale = app
        .api(
            Method::POST,
            "/api/v1/legal/acceptances",
            Some(&accept(vec![v1.id.to_string()])),
            Some(&token),
        )
        .await;
    let anonymous = app
        .api(Method::GET, "/api/v1/legal/status", None, None)
        .await;

    let item = &before.json()["data"]["items"][0];
    assert_eq!(item["type"], "terms");
    assert_eq!(item["currentId"], v1.id.to_string());
    assert_eq!(item["mustAccept"], true);
    assert_eq!(item["acceptedVersion"], json!(null));
    assert_eq!(item["url"], "http://localhost:3000/terms");
    assert_eq!(accepted.status, StatusCode::CREATED);
    assert_eq!(accepted.json()["data"]["accepted"], 1);
    assert_eq!(after.json()["data"]["items"][0]["mustAccept"], false);
    let item = &changed.json()["data"]["items"][0];
    assert_eq!(item["currentId"], v2.id.to_string());
    assert_eq!(item["mustAccept"], true);
    assert_eq!(item["acceptedVersion"], 1);
    assert_eq!(item["changeSummary"], "No spam allowed.");
    assert_eq!(stale.status, StatusCode::CONFLICT);
    assert_eq!(stale.json()["error"]["code"], "legal_version_not_current");
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let recorded = app.fakes.legal.acceptances();
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0].locale, "en",
        "no Bangla text: the English one was accepted"
    );
}

#[tokio::test]
async fn an_announced_version_shows_before_its_date() {
    let app = TestApp::new().await;
    publish_terms(&app, "Version one.", "", at_once(true)).await;
    let in_30_days = app.fakes.clock.now() + Duration::days(30);
    publish_terms(
        &app,
        "Version two.",
        "New rules for content.",
        PublishInput {
            effective_at: Some(in_30_days),
            requires_acceptance: true,
        },
    )
    .await;

    let current = app.get("/terms", None).await;
    let next = app.get("/terms/v/2", None).await;
    let missing = app.get("/terms/v/9", None).await;
    let api = app
        .api(Method::GET, "/api/v1/legal/terms", None, None)
        .await;
    let in_app = app.get("/en/terms?view=app", None).await;

    assert!(current.body.contains("Version one."));
    assert!(current.body.contains("An updated version takes effect on"));
    assert!(current.body.contains("New rules for content."));
    assert!(next.body.contains("Version two."));
    assert!(next.body.contains("This is not the version in effect."));
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    let data = &api.json()["data"];
    assert_eq!(data["version"], 1);
    assert_eq!(data["upcoming"]["version"], 2);
    assert_eq!(data["upcoming"]["changeSummary"], "New rules for content.");
    assert_eq!(api.header("cache-control"), Some("public, max-age=300"));
    assert!(in_app.body.contains("Version one."));
    assert!(!in_app.body.contains("Get the app"));
}

#[tokio::test]
async fn only_admins_with_the_permissions_edit_or_publish() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    app.add_admin_with_permissions("editor@example.com", &["legal.view", "legal.edit"])
        .await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let editor = app.sign_in_as("editor@example.com").await;

    let viewer_list = app.get("/admin/legal", Some(&viewer)).await;
    let viewer_start = app
        .post_form(
            "/admin/legal/drafts",
            "doc_type=privacy",
            Some(&viewer),
            false,
        )
        .await;
    let editor_start = app
        .post_form(
            "/admin/legal/drafts",
            "doc_type=privacy",
            Some(&editor),
            false,
        )
        .await;
    let draft = app
        .get(editor_start.header("location").unwrap(), Some(&editor))
        .await;

    assert_eq!(viewer_list.status, StatusCode::OK);
    assert!(
        !viewer_list.body.contains("name=\"doc_type\""),
        "no Start a draft button"
    );
    assert_eq!(viewer_start.status, StatusCode::FORBIDDEN);
    assert_eq!(editor_start.status, StatusCode::SEE_OTHER);
    assert!(draft.body.contains("Save draft"));
    assert!(
        !draft.body.contains("Publish version"),
        "no publish permission"
    );
}
