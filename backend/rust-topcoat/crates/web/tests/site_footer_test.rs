//! The public site's footer: what the app is, link columns, the owner and
//! the year, and the store trademark notes.

mod common;

use chrono::Datelike;
use common::TestApp;

/// The page's `<footer>` element.
fn footer(body: &str) -> &str {
    let start = body.find("<footer").expect("a footer");
    let end = body[start..].find("</footer>").expect("a closed footer") + start;
    &body[start..end]
}

#[tokio::test]
async fn the_footer_says_what_the_app_is_and_links_every_part_of_the_site() {
    let app = TestApp::new().await;
    let year = chrono::Utc::now().year();

    for path in ["/", "/faq", "/privacy"] {
        let page = app.get(path, None).await;
        let footer = footer(&page.body);

        assert!(
            footer.contains("KMP.BD works on Android, iOS, desktop and the web."),
            "{path}: a line about the app"
        );
        for heading in ["The app", "Help", "Legal"] {
            assert!(
                footer.contains(&format!(">{heading}</h2>")),
                "{path}: no {heading} column"
            );
        }
        assert_eq!(
            footer.matches(r#"href="/faq""#).count(),
            1,
            "{path}: once, under Help"
        );
        for link in [
            "/#features",
            "/#how-it-works",
            "/#download",
            "/faq",
            "/contact",
            "/privacy",
            "/terms",
        ] {
            assert!(
                footer.contains(&format!(r#"href="{link}""#)),
                "{path}: no link to {link}"
            );
        }
        assert!(
            footer.contains(&format!("© {year} KMP.BD. All rights reserved.")),
            "{path}"
        );
        assert!(footer.contains("Google Play is a trademark of Google LLC."));
        assert!(footer.contains("App Store is a trademark of Apple Inc."));
        assert!(
            !footer.contains("mailto:"),
            "no support email until one is set"
        );
    }
}

#[tokio::test]
async fn the_footer_uses_the_company_name_support_email_and_about_text_from_settings() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let saved = app
        .post_form(
            "/admin/settings/save",
            "_module=settings&settings.company_name=Acme+Ltd&settings.support_email=help%40acme.test&settings.about_text%5Ben%5D=Budgets+for+busy+families.",
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Settings saved."), "{}", saved.body);
    let year = chrono::Utc::now().year();

    let page = app.get("/", None).await;
    let footer = footer(&page.body);

    assert!(footer.contains("Budgets for busy families."));
    assert!(
        !footer.contains("works on Android, iOS"),
        "the about text replaces the built-in line"
    );
    assert!(footer.contains(r#"href="mailto:help@acme.test""#));
    assert!(footer.contains(&format!("© {year} Acme Ltd. All rights reserved.")));
}

#[tokio::test]
async fn the_footer_follows_the_page_language() {
    let app = TestApp::new().await;

    let page = app.get("/bn", None).await;
    let footer = footer(&page.body);

    for heading in ["অ্যাপ", "সাহায্য", "আইনি তথ্য"] {
        assert!(
            footer.contains(&format!(">{heading}</h2>")),
            "no {heading} column"
        );
    }
    assert!(footer.contains(r#"href="/bn/faq""#));
    assert!(footer.contains("সর্বস্বত্ব সংরক্ষিত"));
}
