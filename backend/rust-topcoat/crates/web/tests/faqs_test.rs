//! FAQs (roadmap 2.2): the admin list, form, moves and import, the website
//! and the app API.

mod common;

use app_core::locale::Localized;
use app_domain::{
    auth::AdminStatus,
    faqs::{Faq, FaqInput},
};
use common::{TestApp, VIEWER_EMAIL};
use http::{Method, Request, StatusCode, header};
use topcoat::router::Body;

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

/// Adds FAQs through the service: `(english question, bangla question,
/// shown)`; answers are "Answer to …".
async fn seed(app: &TestApp, rows: &[(&str, &str, bool)]) -> Vec<Faq> {
    let owner = app
        .fakes
        .add_admin("seed@example.com", AdminStatus::Active)
        .await
        .actor();
    let faqs = app.fakes.faqs_service();
    let mut created = Vec::new();
    for (english, bangla, active) in rows {
        let mut question = Localized::new().with("en", english);
        let mut answer = Localized::new().with("en", &format!("Answer to *{english}*"));
        if !bangla.is_empty() {
            question.set("bn", bangla);
            answer.set("bn", &format!("উত্তর: {bangla}"));
        }
        created.push(
            faqs.create(
                &owner,
                FaqInput {
                    question,
                    answer,
                    active: *active,
                },
            )
            .await
            .unwrap(),
        );
    }
    created
}

fn questions(app_body: &str, wanted: &[&str]) -> Vec<usize> {
    wanted
        .iter()
        .map(|question| app_body.find(question).unwrap_or(usize::MAX))
        .collect()
}

#[tokio::test]
async fn the_site_shows_active_faqs_in_order_with_translations() {
    let app = TestApp::new().await;
    seed(
        &app,
        &[
            ("Is it free?", "এটা কি ফ্রি?", true),
            ("Secret plans?", "", false),
            ("Which devices?", "", true),
        ],
    )
    .await;

    let home = app.get("/", None).await;
    let faq = app.get("/faq", None).await;
    let bangla = app.get("/bn/faq", None).await;
    let in_app = app.get("/bn/faq?view=app", None).await;
    let sitemap = app.get("/sitemap.xml", None).await;

    let positions = questions(&home.body, &["Is it free?", "Which devices?"]);
    assert!(positions[0] < positions[1] && positions[1] < usize::MAX);
    assert!(!home.body.contains("Secret plans?"));
    assert!(home.body.contains("href=\"/faq\""), "nav links to /faq");
    assert!(faq.body.contains("\"@type\":\"FAQPage\""));
    assert!(
        faq.body.contains("<em>Is it free?</em>"),
        "answers are Markdown"
    );
    assert!(faq.body.contains("hreflang=\"bn\""));
    assert!(bangla.body.contains("এটা কি ফ্রি?"));
    assert!(
        bangla.body.contains("lang=\"en\"") && bangla.body.contains("Which devices?"),
        "untranslated FAQs fall back, marked as English"
    );
    assert!(!in_app.body.contains("Get the app"));
    assert!(sitemap.body.contains("/faq</loc>"));
    assert!(sitemap.body.contains("/bn/faq</loc>"));
}

#[tokio::test]
async fn without_faqs_the_landing_section_is_hidden() {
    let app = TestApp::new().await;

    let home = app.get("/", None).await;
    let faq = app.get("/faq", None).await;
    let sitemap = app.get("/sitemap.xml", None).await;

    assert!(!home.body.contains("id=\"faq\""));
    assert!(faq.body.contains("No questions yet"));
    assert!(!faq.body.contains("FAQPage"));
    assert!(!sitemap.body.contains("/faq</loc>"));
}

#[tokio::test]
async fn an_admin_adds_edits_moves_and_deletes() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let form = |question: &str, answer: &str, revision: u32| {
        format!(
            "{}={}&{}={}&active=true&revision={revision}",
            encode("question[en]"),
            encode(question),
            encode("answer[en]"),
            encode(answer)
        )
    };

    let refused = app
        .post_form(
            "/admin/faqs/new",
            &form("", "<b>no</b>", 0),
            Some(&cookie),
            true,
        )
        .await;
    for question in ["First?", "Second?"] {
        let added = app
            .post_form(
                "/admin/faqs/new",
                &form(question, "Yes.", 0),
                Some(&cookie),
                true,
            )
            .await;
        assert_eq!(added.header("hx-redirect"), Some("/admin/faqs"));
    }
    let faqs = app.fakes.faqs_service().list().await.unwrap();
    let second = faqs[1].id;
    let moved = app
        .post_form(&format!("/admin/faqs/{second}/up"), "", Some(&cookie), true)
        .await;
    let saved = app
        .post_form(
            &format!("/admin/faqs/{second}/save"),
            &form("Second, edited?", "Yes.", 1),
            Some(&cookie),
            true,
        )
        .await;
    let stale = app
        .post_form(
            &format!("/admin/faqs/{second}/save"),
            &form("Lost?", "Yes.", 1),
            Some(&cookie),
            true,
        )
        .await;
    let deleted = app
        .post_form(
            &format!("/admin/faqs/{}/delete", faqs[0].id),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let list = app.get("/admin/faqs", Some(&cookie)).await;

    assert!(refused.body.contains("Check the fields marked in red"));
    let order = questions(&moved.body, &["Second?", "First?"]);
    assert!(order[0] < order[1], "the moved list comes back for htmx");
    assert!(moved.body.contains("id=\"faq-list\""));
    assert!(saved.body.contains("Saved."));
    assert!(stale.body.contains("Someone else saved this FAQ"));
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/faqs"));
    assert!(list.body.contains("Second, edited?"));
    assert!(!list.body.contains("First?"));
}

#[tokio::test]
async fn import_checks_first_then_adds_or_replaces_and_export_round_trips() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    seed(&app, &[("Old?", "", true)]).await;
    let pasted = "question[en]\tanswer[en]\tquestion[bn]\tanswer[bn]\tactive\n\
                  New?\tYes.\tনতুন?\tহ্যাঁ।\tyes\n\
                  Hidden?\tYes.\t\t\tno\n";
    let body = |csv: &str, mode: &str| format!("csv={}&mode={mode}", encode(csv));

    let page = app.get("/admin/faqs/import", Some(&cookie)).await;
    let broken = app
        .post_form(
            "/admin/faqs/import/preview",
            &body("question,answer\n,Yes.\nOld?,Yes.", "add"),
            Some(&cookie),
            true,
        )
        .await;
    let checked = app
        .post_form(
            "/admin/faqs/import/preview",
            &body(pasted, "add"),
            Some(&cookie),
            true,
        )
        .await;
    let imported = app
        .post_form(
            "/admin/faqs/import",
            &body(pasted, "add"),
            Some(&cookie),
            true,
        )
        .await;
    let after_add = app.fakes.faqs_service().list().await.unwrap();
    let export = app.get("/admin/faqs/export", Some(&cookie)).await;
    let replace_check = app
        .post_form(
            "/admin/faqs/import/preview",
            &body(&export.body, "replace"),
            Some(&cookie),
            true,
        )
        .await;
    let replaced = app
        .post_form(
            "/admin/faqs/import",
            &body(&export.body, "replace"),
            Some(&cookie),
            true,
        )
        .await;
    let after_replace = app.fakes.faqs_service().list().await.unwrap();

    assert!(
        page.body
            .contains("question[en],answer[en],question[bn],answer[bn],active")
    );
    assert!(broken.body.contains("2 of 2 rows have problems"));
    assert!(
        broken
            .body
            .contains("This question is already in the list.")
    );
    assert!(!broken.body.contains("Import 2 FAQs"));
    assert!(
        checked
            .body
            .contains("2 FAQs ready to add after the current 1.")
    );
    assert!(checked.body.contains("Import 2 FAQs"));
    assert_eq!(imported.header("hx-redirect"), Some("/admin/faqs"));
    assert_eq!(after_add.len(), 3);
    assert_eq!(after_add[1].question.exact("bn"), Some("নতুন?"));
    assert!(!after_add[2].active);
    assert_eq!(
        export.header("content-type"),
        Some("text/csv; charset=utf-8")
    );
    assert!(
        replace_check
            .body
            .contains("They replace all 3 current FAQs.")
    );
    assert!(replace_check.body.contains("hx-confirm"));
    assert_eq!(replaced.header("hx-redirect"), Some("/admin/faqs"));
    let summary = |faqs: &[Faq]| -> Vec<(Localized, Localized, bool)> {
        faqs.iter()
            .map(|faq| (faq.question.clone(), faq.answer.clone(), faq.active))
            .collect()
    };
    assert_eq!(
        summary(&after_replace),
        summary(&after_add),
        "export → import keeps everything"
    );
}

#[tokio::test]
async fn the_app_reads_faqs_with_caching_and_per_item_fallback() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let faqs = seed(
        &app,
        &[
            ("Is it free?", "এটা কি ফ্রি?", true),
            ("Which devices?", "", true),
            ("Hidden?", "", false),
        ],
    )
    .await;

    let response = app
        .api(Method::GET, "/api/v1/faqs?locale=bn", None, None)
        .await;
    let tag = response.header("etag").unwrap().to_owned();
    let conditional = |tag: String| {
        Request::builder()
            .uri("/api/v1/faqs?locale=bn")
            .header(header::IF_NONE_MATCH, tag)
            .body(Body::empty())
            .unwrap()
    };
    let again = app.send(conditional(tag.clone())).await;
    app.post_form(
        &format!("/admin/faqs/{}/up", faqs[1].id),
        "",
        Some(&cookie),
        true,
    )
    .await;
    let after_move = app.send(conditional(tag)).await;

    assert_eq!(
        response.header("cache-control"),
        Some("public, max-age=300")
    );
    let data = &response.json()["data"];
    assert_eq!(data["locale"], "bn");
    assert_eq!(data["url"], "http://localhost:3000/bn/faq");
    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "hidden FAQs are left out");
    assert_eq!(items[0]["question"], "এটা কি ফ্রি?");
    assert_eq!(items[0]["fallback"], false);
    assert_eq!(items[1]["locale"], "en");
    assert_eq!(items[1]["fallback"], true);
    assert_eq!(
        items[1]["answerHtml"],
        "<p>Answer to <em>Which devices?</em></p>\n"
    );
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(after_move.status, StatusCode::OK, "a move changes the ETag");
}

#[tokio::test]
async fn viewers_read_and_export_but_change_nothing() {
    let app = TestApp::new().await;
    let faqs = seed(&app, &[("A?", "", true), ("B?", "", true)]).await;
    app.add_viewer().await;
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;

    let list = app.get("/admin/faqs", Some(&viewer)).await;
    let edit = app
        .get(&format!("/admin/faqs/{}", faqs[0].id), Some(&viewer))
        .await;
    let export = app.get("/admin/faqs/export", Some(&viewer)).await;
    let new = app.get("/admin/faqs/new", Some(&viewer)).await;
    let import = app.get("/admin/faqs/import", Some(&viewer)).await;
    let moved = app
        .post_form(
            &format!("/admin/faqs/{}/down", faqs[0].id),
            "",
            Some(&viewer),
            true,
        )
        .await;
    let save = app
        .post_form(
            &format!("/admin/faqs/{}/save", faqs[0].id),
            "revision=1",
            Some(&viewer),
            true,
        )
        .await;

    assert_eq!(list.status, StatusCode::OK);
    assert!(!list.body.contains("New FAQ"));
    assert!(!list.body.contains("Move up"));
    assert!(edit.body.contains("<fieldset disabled"));
    assert!(!edit.body.contains("Delete FAQ"));
    assert_eq!(export.status, StatusCode::OK);
    assert_eq!(new.status, StatusCode::FORBIDDEN);
    assert_eq!(import.status, StatusCode::FORBIDDEN);
    assert_eq!(moved.status, StatusCode::FORBIDDEN);
    assert_eq!(save.status, StatusCode::FORBIDDEN);
}
