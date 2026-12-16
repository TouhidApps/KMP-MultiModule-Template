//! Feedback (roadmap 4.1): sending from the app with and without an
//! account, the limits, and the admin pages.

mod common;

use app_domain::{
    feedback::{Feedback, FeedbackStatus},
    users::account::{AccountRepository, SignInMeta, SignUp},
};
use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

const PATH: &str = "/api/v1/feedback";
const INSTALL: (&str, &str) = ("x-installation-id", "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f");
const BUG: [(&str, &str); 7] = [
    ("category", "bug"),
    ("message", "It crashes <b>here</b>."),
    ("platform", "android"),
    ("appVersion", "1.2.0"),
    ("build", "12"),
    ("osVersion", "15"),
    ("model", "Pixel 9"),
];

/// The smallest PNG header the upload check accepts.
fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(1080_u32.to_be_bytes());
    bytes.extend(2400_u32.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

async fn send_bug(app: &TestApp) -> Feedback {
    let sent = app
        .api_multipart(PATH, &BUG, Some(&png()), &[INSTALL])
        .await;
    assert_eq!(sent.status, StatusCode::CREATED, "{}", sent.body);
    app.fakes.feedback.all().pop().unwrap()
}

#[tokio::test]
async fn the_app_sends_feedback_signed_out_or_signed_in() {
    let app = TestApp::new().await;
    let signed_out = app
        .api_multipart(PATH, &BUG, Some(&png()), &[INSTALL])
        .await;
    let tokens = app
        .fakes
        .account_service()
        .register(
            &SignUp {
                email: "ada@example.com",
                password: "correct horse battery",
                name: None,
            },
            &SignInMeta::default(),
        )
        .await
        .unwrap();
    let bearer = format!("Bearer {}", tokens.access_token);
    let signed_in = app
        .api_multipart(
            PATH,
            &[("category", "praise"), ("message", "Lovely app")],
            None,
            &[("authorization", &bearer)],
        )
        .await;
    let expired = app
        .api_multipart(PATH, &BUG, None, &[("authorization", "Bearer old")])
        .await;

    assert_eq!(
        signed_out.status,
        StatusCode::CREATED,
        "{}",
        signed_out.body
    );
    assert_eq!(signed_out.header("cache-control"), Some("no-store"));
    assert!(signed_out.json()["data"]["createdAt"].is_string());
    assert_eq!(signed_in.status, StatusCode::CREATED, "{}", signed_in.body);
    assert_eq!(expired.status, StatusCode::UNAUTHORIZED);
    let all = app.fakes.feedback.all();
    assert_eq!(all.len(), 2);
    assert_eq!(signed_out.json()["data"]["id"], all[0].id.to_string());
    assert_eq!(
        all[0].installation_id.map(|id| id.to_string()).as_deref(),
        Some(INSTALL.1)
    );
    assert_eq!(all[0].device.summary(), "Pixel 9 · Android 15 · 1.2.0 (12)");
    assert!(all[0].screenshot_id.is_some() && !all[0].from_account);
    assert_eq!(all[1].user_email.as_deref(), Some("ada@example.com"));
}

#[tokio::test]
async fn bad_requests_answer_with_the_error_envelope() {
    let app = TestApp::new().await;

    let invalid = app
        .api_multipart(
            PATH,
            &[("message", "hi"), ("email", "nope")],
            Some(b"not a picture"),
            &[],
        )
        .await;
    let not_a_picture = app
        .api_multipart(PATH, &BUG, Some(b"not a picture"), &[])
        .await;
    let bad_install = app
        .api_multipart(PATH, &BUG, None, &[("x-installation-id", "phone")])
        .await;
    let json = app
        .api(
            http::Method::POST,
            PATH,
            Some(&serde_json::json!({"message": "It crashes"})),
            None,
        )
        .await;
    let huge = vec![0_u8; 6 * 1024 * 1024 + 1];
    let too_large = app.api_multipart(PATH, &BUG, Some(&huge), &[]).await;

    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    let fields = &invalid.json()["error"]["fields"];
    for field in ["category", "message", "email"] {
        assert!(fields[field].is_array(), "{field}: {fields}");
    }
    assert!(not_a_picture.json()["error"]["fields"]["screenshot"].is_array());
    assert!(bad_install.json()["error"]["fields"]["installationId"].is_array());
    assert_eq!(json.status, StatusCode::BAD_REQUEST);
    assert_eq!(json.json()["error"]["code"], "bad_request");
    assert_eq!(too_large.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(too_large.json()["error"]["code"], "content_too_large");
    assert_eq!(app.fakes.feedback.all(), []);
}

#[tokio::test]
async fn one_install_is_limited() {
    let app = TestApp::new().await;
    for _ in 0..5 {
        send_bug(&app).await;
    }

    let sixth = app.api_multipart(PATH, &BUG, None, &[INSTALL]).await;

    assert_eq!(sixth.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(sixth.json()["error"]["code"], "too_many_requests");
}

#[tokio::test]
async fn admins_read_filter_move_note_and_delete() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let bug = send_bug(&app).await;
    let url = format!("/admin/feedback/{}", bug.id);

    let dashboard = app.get("/admin", Some(&cookie)).await;
    let list = app.get("/admin/feedback?status=new", Some(&cookie)).await;
    let none = app
        .htmx_get("/admin/feedback/rows?category=praise", Some(&cookie))
        .await;
    let bad_filter = app.get("/admin/feedback?status=lost", Some(&cookie)).await;
    let page = app.get(&url, Some(&cookie)).await;
    assert!(dashboard.body.contains("1 new feedback message."));
    assert!(dashboard.body.contains("/admin/feedback?status=new"));
    assert!(list.body.contains("New (1)") && list.body.contains("Resolved (0)"));
    assert!(list.body.contains("It crashes &lt;b&gt;here&lt;/b&gt;."));
    assert!(none.body.contains("No feedback here."));
    assert_eq!(bad_filter.status, StatusCode::BAD_REQUEST);
    assert!(page.body.contains("Pixel 9 · Android 15 · 1.2.0 (12)"));
    assert!(page.body.contains("No address to answer to."));
    assert!(!page.body.contains("<b>here</b>"), "shown as text");
    let start = page.body.find("/files/private/").expect("a signed link");
    let link: String = page.body[start..]
        .chars()
        .take_while(|character| *character != '"')
        .collect();
    let link = link.replace("&amp;", "&");
    let image = app.get(&link, None).await;
    let unsigned = app.get(link.split('?').next().unwrap(), None).await;
    assert_eq!(image.bytes, png());
    assert_eq!(unsigned.status, StatusCode::NOT_FOUND);

    let post = async |action: &str, form: &str| {
        app.post_form(&format!("{url}/{action}"), form, Some(&cookie), true)
            .await
    };
    let moved = post("status", "status=in_progress").await;
    let unknown = post("status", "status=lost").await;
    let noted = post("notes", "note=Seen+on+tablets").await;
    let empty = post("notes", "note=+").await;
    assert!(moved.body.contains("In progress") && moved.body.contains("Changed "));
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert!(noted.body.contains("Seen on tablets"));
    assert!(empty.body.contains("Write a note.") && empty.body.contains("Seen on tablets"));
    assert_eq!(
        app.fakes.feedback.all()[0].status,
        FeedbackStatus::InProgress
    );

    let deleted = post("delete", "").await;
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/feedback"));
    assert_eq!(app.fakes.feedback.all(), []);
    assert_eq!(
        app.get(&url, Some(&cookie)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.get(&link, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn viewers_only_read_and_other_roles_see_nothing() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    app.add_admin_with_permissions("pages@example.com", &["pages.view"])
        .await;
    let bug = send_bug(&app).await;
    let url = format!("/admin/feedback/{}", bug.id);
    let viewer = app.sign_in_as(VIEWER_EMAIL).await;
    let other = app.sign_in_as("pages@example.com").await;

    let page = app.get(&url, Some(&viewer)).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Delete feedback") && !page.body.contains("Add note"));
    for (action, form) in [
        ("status", "status=resolved"),
        ("notes", "note=Hi"),
        ("delete", ""),
    ] {
        let refused = app
            .post_form(&format!("{url}/{action}"), form, Some(&viewer), true)
            .await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{action}");
    }
    let hidden = app.get("/admin/feedback", Some(&other)).await;
    let dashboard = app.get("/admin", Some(&other)).await;
    assert_eq!(hidden.status, StatusCode::FORBIDDEN);
    assert!(!dashboard.body.contains("feedback"));
}

#[tokio::test]
async fn deleting_an_account_deletes_its_feedback() {
    let app = TestApp::new().await;
    let tokens = app
        .fakes
        .account_service()
        .register(
            &SignUp {
                email: "ada@example.com",
                password: "correct horse battery",
                name: None,
            },
            &SignInMeta::default(),
        )
        .await
        .unwrap();
    let bearer = format!("Bearer {}", tokens.access_token);
    app.api_multipart(PATH, &BUG, Some(&png()), &[("authorization", &bearer)])
        .await;

    app.fakes.accounts.delete(tokens.user.id).await.unwrap();
    let deleted = app.fakes.feedback_service().delete_orphans().await.unwrap();

    assert_eq!(deleted, 1);
    assert_eq!(app.fakes.feedback.all(), []);
}
