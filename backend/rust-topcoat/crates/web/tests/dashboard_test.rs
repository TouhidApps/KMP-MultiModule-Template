//! The dashboard (roadmap 5.10): cards from the modules, for those who may
//! see them, without the ones that are off.

mod common;

use app_domain::system_health::BackupHealth;
use common::TestApp;
use http::StatusCode;

/// The text between the tags of `body` that follow `label`, up to the end of
/// its card.
fn card<'a>(body: &'a str, label: &str) -> &'a str {
    let start = body
        .find(&format!(">{label}</p>"))
        .unwrap_or_else(|| panic!("no card `{label}`"));
    let rest = &body[start..];
    &rest[..rest.find("</a>").expect("cards are links")]
}

#[tokio::test]
async fn the_owner_sees_the_cards_of_every_module() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.fakes.system.set_backups(BackupHealth {
        last_at: None,
        is_scheduled: true,
    });

    let body = app.get("/admin", Some(&cookie)).await.body;

    for heading in ["People", "App and website", "Health", "Recent activity"] {
        assert!(body.contains(&format!(">{heading}</h2>")), "{heading}");
    }
    for label in [
        "Total users",
        "Devices",
        "Sign-ins",
        "Open feedback",
        "Active installs",
        "Website visits",
        "App errors",
        "Server errors",
        "Failed outgoing calls",
        "Refused API calls",
        "Server",
        "Last backup",
        "Maintenance",
    ] {
        card(&body, label);
    }
    assert!(body.contains("Active installs per day"));
    assert!(body.contains("Visits per day"));
    assert!(body.contains(r#"href="/admin/app-errors""#));
    assert!(
        !body.contains("Last push opened"),
        "nothing was sent, so there is no rate"
    );
}

#[tokio::test]
async fn a_card_that_needs_a_look_says_so() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let before = app.get("/admin", Some(&cookie)).await.body;
    assert!(card(&before, "Server").contains("No problems"));
    assert!(!card(&before, "Server").contains("Check"));

    app.fakes.system.change(|_, queue| queue.failed_today = 2);
    let after = app.get("/admin", Some(&cookie)).await.body;
    let server = card(&after, "Server");
    assert!(server.contains("1 problem") && server.contains("Check"));
}

#[tokio::test]
async fn what_is_turned_off_has_no_card() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    // A toggle that is missing from the form is off.
    for (module, others, label) in [
        (
            "app_analytics",
            "app_analytics.keep_days=90",
            "Active installs",
        ),
        (
            "web_analytics",
            "web_analytics.keep_days=90",
            "Website visits",
        ),
        (
            "app_errors",
            "app_errors.spike_threshold=50&app_errors.keep_days=30",
            "App errors",
        ),
        (
            "rate_limits",
            "rate_limits.per_address=600&rate_limits.per_install=120\
             &rate_limits.per_user=120&rate_limits.keep_days=30",
            "Refused API calls",
        ),
    ] {
        let form = format!("_module={module}&{others}");
        let saved = app
            .post_form("/admin/settings/save", &form, Some(&cookie), true)
            .await;
        assert!(saved.body.contains("Settings saved."), "{}", saved.body);
        let page = app.get("/admin", Some(&cookie)).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(!page.body.contains(&format!(">{label}</p>")), "{label}");
    }
    let body = app.get("/admin", Some(&cookie)).await.body;
    assert!(!body.contains("per day"), "no charts either");
    assert!(
        !body.contains(">App and website</h2>"),
        "an empty group has no heading"
    );
    assert!(
        !body.contains(">Last backup</p>"),
        "its schedule is not on in this test"
    );
}

#[tokio::test]
async fn admins_see_only_the_cards_they_may_open() {
    let app = TestApp::new().await;
    for (email, permission, label) in [
        ("a@example.com", "app_errors.view", "App errors"),
        ("b@example.com", "web_analytics.view", "Website visits"),
        ("c@example.com", "devices.view", "Devices"),
        ("d@example.com", "system_health.view", "Server"),
    ] {
        app.add_admin_with_permissions(email, &[permission]).await;
        let cookie = app.sign_in_as(email).await;
        let body = app.get("/admin", Some(&cookie)).await.body;
        card(&body, label);
        let cards = body.matches("data-kpi").count();
        let expected = if label == "Website visits" { 2 } else { 1 };
        assert_eq!(cards, expected, "{label}");
    }

    app.add_admin_with_permissions("e@example.com", &["faqs.view"])
        .await;
    let cookie = app.sign_in_as("e@example.com").await;
    let body = app.get("/admin", Some(&cookie)).await.body;
    assert!(body.contains("Nothing to show yet"));
    assert!(!body.contains("data-kpi"));
}
