//! The landing page's content (roadmap 6.1): the form on `/admin/landing`,
//! its preview, and what visitors see on `/`.

mod common;

use common::{TestApp, VIEWER_EMAIL};
use http::StatusCode;

/// A urlencoded form from `(name, value)` pairs.
fn form(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

const IMAGE: &str = "https://cdn.example.com/hero.png";

#[tokio::test]
async fn a_save_shows_on_the_next_visit() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let before = app.get("/", None).await;
    let saved = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("announcement[en]", "Eid sale: 20% off"),
                ("announcement_link", "/contact"),
                ("hero_title[en]", "Money, sorted"),
                ("hero_title[bn]", "টাকার হিসাব"),
                ("hero_image_url", IMAGE),
                ("hero_image_alt[en]", "The app's home screen"),
                ("button_label[en]", "Try it"),
                ("button_link", "https://example.com/try"),
                ("feature_0_icon", "💸"),
                ("feature_0_title[en]", "Budgets"),
                ("feature_0_text[en]", "Plan your month."),
                ("closing_title[en]", "Start today"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let after = app.get("/", None).await;

    assert!(before.body.contains("KMP.BD in your pocket"));
    assert!(!before.body.contains("id=\"announcement\""));
    assert!(saved.body.contains("Saved."));
    assert!(saved.body.contains("name=\"revision\" value=\"1\""));
    for shown in [
        "id=\"announcement\"",
        "Eid sale: 20% off",
        "href=\"/contact\"",
        "Money, sorted",
        IMAGE,
        "href=\"https://example.com/try\"",
        "Try it",
        "Budgets",
        "Start today",
        // Not changed: still the built-in text.
        "Made for the way you use your phone",
    ] {
        assert!(after.body.contains(shown), "missing {shown}");
    }
    assert!(!after.body.contains("KMP.BD in your pocket"));
    assert!(
        !after.body.contains("Every platform"),
        "written features replace the built-in ones"
    );
}

#[tokio::test]
async fn bad_links_are_refused_and_the_text_stays_in_the_form() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("hero_title[en]", "Keep me"),
                ("hero_image_url", "http://example.com/a.png"),
                ("button_link", "javascript:alert(1)"),
                ("announcement_link", "//other.example"),
                ("feature_2_title[en]", "No icon"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let site = app.get("/", None).await;

    assert!(refused.body.contains("Check the fields marked in red"));
    assert!(refused.body.contains("Keep me"));
    assert_eq!(
        refused.body.matches("a part of this page such as").count(),
        2,
        "both links"
    );
    assert!(
        refused
            .body
            .contains("Use an https:// address or an image from the media library.")
    );
    assert!(refused.body.contains("Add an emoji."));
    assert!(!site.body.contains("Keep me"));
}

#[tokio::test]
async fn text_is_escaped_on_the_site_and_in_the_preview() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let attack = form(&[
        ("revision", "0"),
        ("hero_title[en]", "<script>alert(1)</script>"),
    ]);

    let preview = app
        .post_form("/admin/landing/preview", &attack, Some(&cookie), true)
        .await;
    app.post_form("/admin/landing/save", &attack, Some(&cookie), true)
        .await;
    let site = app.get("/", None).await;

    assert!(site.body.contains("&lt;script&gt;alert(1)"));
    assert!(!site.body.contains("<script>alert"));
    assert!(!preview.body.contains("<script"));
    assert!(
        preview.body.contains("&amp;lt;script&amp;gt;alert(1)"),
        "escaped twice: once for the page, once for the attribute"
    );
}

#[tokio::test]
async fn the_preview_shows_the_real_page_per_language_without_saving() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let preview = app
        .post_form(
            "/admin/landing/preview",
            &form(&[
                ("revision", "0"),
                ("hero_title[en]", "Draft title"),
                ("hero_title[bn]", "খসড়া শিরোনাম"),
                ("button_link", "javascript:alert(1)"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let site = app.get("/", None).await;

    assert_eq!(preview.status, StatusCode::OK);
    assert_eq!(preview.body.matches("<iframe").count(), 2);
    assert_eq!(
        preview.body.matches("sandbox=\"\"").count(),
        2,
        "nothing in the preview can run or open"
    );
    assert!(
        !preview.body.contains("<head"),
        "htmx removes the first <head> of a response, with its stylesheet, \
         even inside an attribute"
    );
    assert_eq!(preview.body.matches("&lt;head>").count(), 2);
    assert!(preview.body.contains("Draft title"));
    assert!(preview.body.contains("খসড়া শিরোনাম"));
    assert!(preview.body.contains("Google Play"), "the whole page");
    assert!(
        !preview.body.contains("javascript:"),
        "a refused link is not used"
    );
    assert!(!site.body.contains("Draft title"));
}

#[tokio::test]
async fn features_move_up_and_down_before_saving() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let fields = [
        ("revision", "0"),
        ("feature_0_icon", "1️⃣"),
        ("feature_0_title[en]", "One"),
        ("feature_1_icon", "2️⃣"),
        ("feature_1_title[en]", "Two"),
    ];

    let moved = app
        .post_form(
            "/admin/landing/move",
            &form(&[&fields[..], &[("move", "feature-1-up")]].concat()),
            Some(&cookie),
            true,
        )
        .await;
    let at_the_top = app
        .post_form(
            "/admin/landing/move",
            &form(&[&fields[..], &[("move", "feature-0-up")]].concat()),
            Some(&cookie),
            true,
        )
        .await;
    let nonsense = app
        .post_form(
            "/admin/landing/move",
            &form(&[&fields[..], &[("move", "feature-99-down")]].concat()),
            Some(&cookie),
            true,
        )
        .await;

    let first = |body: &str| body.find("value=\"One\"") < body.find("value=\"Two\"");
    assert!(!first(&moved.body), "Two is first now");
    assert!(moved.body.contains("Save to keep the new order."));
    assert!(first(&at_the_top.body));
    assert!(first(&nonsense.body));
}

#[tokio::test]
async fn a_save_over_someone_elses_is_refused() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let save = |title: &'static str| form(&[("revision", "0"), ("hero_title[en]", title)]);

    app.post_form("/admin/landing/save", &save("First"), Some(&cookie), true)
        .await;
    let stale = app
        .post_form("/admin/landing/save", &save("Second"), Some(&cookie), true)
        .await;

    assert!(stale.body.contains("Someone else saved the landing page"));
    assert!(stale.body.contains("Second"), "the text stays");
    assert!(app.get("/", None).await.body.contains("First"));
}

#[tokio::test]
async fn viewers_see_the_form_but_cannot_change_it() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/landing", Some(&cookie)).await;
    let refused = app
        .post_form(
            "/admin/landing/save",
            &form(&[("revision", "0"), ("hero_title[en]", "No")]),
            Some(&cookie),
            true,
        )
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("KMP.BD in your pocket"), "pre-filled");
    assert!(page.body.contains("<fieldset disabled"));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_form_needs_permission() {
    let app = TestApp::new().await;
    app.add_admin_with_permissions("faqs@example.com", &["faqs.view"])
        .await;
    let cookie = app.sign_in_as("faqs@example.com").await;

    let page = app.get("/admin/landing", Some(&cookie)).await;
    let preview = app
        .post_form("/admin/landing/preview", "revision=0", Some(&cookie), true)
        .await;

    assert_eq!(page.status, StatusCode::FORBIDDEN);
    assert_eq!(preview.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_search_title_description_and_share_picture_are_written_in_the_admin() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("share_image_url", "http://example.com/a.png"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    app.post_form(
        "/admin/landing/save",
        &form(&[
            ("revision", "0"),
            ("seo_title[en]", "Budget app for families"),
            (
                "seo_description[en]",
                "Plan the month </script><b>together</b>.",
            ),
            ("share_image_url", "https://cdn.example.com/share.png"),
            ("share_image_alt[en]", "Three phones showing a budget"),
        ]),
        Some(&cookie),
        true,
    )
    .await;
    let page = app.get("/", None).await;

    assert!(
        refused
            .body
            .contains("Use an https:// address or an image from the media library.")
    );
    assert!(
        page.body
            .contains("<title>KMP.BD · Budget app for families</title>")
    );
    assert!(
        page.body.contains(
            r#"<meta name="description" content="Plan the month </script><b>together</b>.">"#
        ),
        "inside a quoted attribute, < is only text"
    );
    assert!(
        page.body
            .contains(r#"<meta property="og:image" content="https://cdn.example.com/share.png">"#)
    );
    assert!(
        page.body
            .contains(r#"<meta property="og:image:alt" content="Three phones showing a budget">"#)
    );
    assert!(
        !page.body.contains(r#"<meta property="og:image:width""#),
        "the size of an admin's picture is unknown"
    );
    assert!(
        page.body.contains("Plan the month \\u003c/script\\u003e"),
        "the text can't end the JSON-LD block"
    );
}

#[tokio::test]
async fn screenshots_and_steps_show_once_written() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let before = app.get("/", None).await;
    let saved = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("screenshots_title[en]", "Take a look"),
                ("screenshot_0_image_url", "https://cdn.example.com/home.png"),
                ("screenshot_0_alt[en]", "The home screen"),
                (
                    "screenshot_2_image_url",
                    "/files/public/2026/12/0193e2a0-0000-7000-8000-000000000001.png",
                ),
                ("screenshot_2_alt[en]", "The budget screen"),
                ("steps_title[en]", "Three steps"),
                ("step_0_title[en]", "Install"),
                ("step_0_text[en]", "Get it from your store."),
                ("step_1_title[en]", "Sign up"),
                ("step_1_text[en]", "With your email."),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let after = app.get("/", None).await;

    assert!(
        !before.body.contains(r#"id="screenshots""#),
        "hidden while empty"
    );
    assert!(
        before.body.contains("Create your account"),
        "How it works has built-in steps"
    );
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    assert!(after.body.contains(r#"id="screenshots""#));
    assert!(after.body.contains("Take a look"));
    assert!(after.body.contains(
        r#"src="https://cdn.example.com/home.png" alt="The home screen" loading="lazy""#
    ));
    assert!(after.body.contains(r#"alt="The budget screen""#));
    assert!(after.body.contains(r#"id="how-it-works""#));
    let install = after.body.find("Install").unwrap();
    let sign_up = after.body.find("Sign up").unwrap();
    assert!(install < sign_up, "in order");
    assert!(
        !after.body.contains("Create your account"),
        "written steps replace the built-in ones"
    );
    assert!(after.body.contains("Get it from your store."));
    assert!(after.body.contains(
        r#""screenshot":["https://cdn.example.com/home.png","http://localhost:3000/files/public/2026/12/0193e2a0-0000-7000-8000-000000000001.png"]"#
    ), "search engines get absolute addresses");
}

#[tokio::test]
async fn screenshots_need_a_picture_and_its_description_and_steps_both_texts() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("screenshot_0_image_url", "http://cdn.example.com/a.png"),
                ("screenshot_0_alt[en]", "A"),
                ("screenshot_1_image_url", "https://cdn.example.com/b.png"),
                ("step_0_title[en]", "Install"),
            ]),
            Some(&cookie),
            true,
        )
        .await;

    assert!(!refused.body.contains("Saved."));
    assert!(
        refused
            .body
            .contains("Use an https:// address or an image from the media library.")
    );
    assert_eq!(
        refused.body.matches(r#"aria-label="has an error""#).count(),
        2,
        "the description of screenshot 2 and the text of step 1"
    );
    assert_eq!(
        refused.body.matches(r#"aria-invalid="true""#).count(),
        1,
        "the picture of screenshot 1; language fields mark errors with the dot"
    );
    assert!(
        refused
            .body
            .contains(r#"value="http://cdn.example.com/a.png""#),
        "the form keeps what was typed"
    );
}

#[tokio::test]
async fn screenshots_and_steps_move_like_features() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let fields = [
        ("revision", "0"),
        ("screenshot_0_image_url", "https://cdn.example.com/one.png"),
        ("screenshot_1_image_url", "https://cdn.example.com/two.png"),
        ("step_0_title[en]", "First step"),
        ("step_1_title[en]", "Second step"),
    ];

    let move_to = |step: &'static str| form(&[&fields[..], &[("move", step)]].concat());
    let screenshots = app
        .post_form(
            "/admin/landing/move",
            &move_to("screenshot-1-up"),
            Some(&cookie),
            true,
        )
        .await
        .body;
    let steps = app
        .post_form(
            "/admin/landing/move",
            &move_to("step-0-down"),
            Some(&cookie),
            true,
        )
        .await
        .body;

    assert!(screenshots.find("two.png") < screenshots.find("one.png"));
    assert!(steps.find("Second step") < steps.find("First step"));
    assert!(
        steps.find("one.png") < steps.find("two.png"),
        "only steps moved"
    );
}

/// The part of `body` from the element with `id` to the end of its section.
fn section<'a>(body: &'a str, id: &str) -> &'a str {
    let start = body
        .find(&format!(r#"id="{id}""#))
        .unwrap_or_else(|| panic!("no section {id}"));
    let rest = &body[start..];
    &rest[..rest.find("</section>").unwrap_or(rest.len())]
}

#[tokio::test]
async fn a_new_site_shows_numbers_detail_rows_steps_and_a_closing_call_to_action() {
    let app = TestApp::new().await;

    let page = app.get("/", None).await;
    let body = &page.body;

    let numbers = section(body, "numbers");
    assert!(numbers.contains("platforms: Android, iOS, desktop and web"));
    assert!(numbers.contains(">4<"), "the value stands out on its own");

    let why = section(body, "why");
    assert!(why.contains("Why people choose KMP.BD"));
    for row in [
        "Pick up where you left off",
        "Always know what is going on",
        "Your data, handled with care",
    ] {
        assert!(why.contains(row), "missing row {row}");
    }
    assert!(
        why.contains("One account on Android, iOS, desktop and web"),
        "rows list their points"
    );
    assert_eq!(
        why.matches("<li").count(),
        9,
        "three points in each of three rows"
    );

    assert!(section(body, "how-it-works").contains("Create your account"));

    let cta = section(body, "get-started");
    assert!(cta.contains("Ready to get started?"));
    assert!(cta.contains(r##"href="#download""##), "the main button");
    assert!(cta.contains(r#"href="/contact""#), "a way to ask first");

    // Order: hero, numbers, features, rows, steps, ..., the call to action last.
    let at = |id: &str| body.find(&format!(r#"id="{id}""#)).unwrap();
    assert!(at("numbers") < at("features"));
    assert!(at("features") < at("why"));
    assert!(at("why") < at("how-it-works"));
    assert!(at("download") < at("get-started"));

    // In Bangla too.
    let bn = app.get("/bn", None).await;
    assert!(bn.body.contains("শুরু করতে প্রস্তুত?"));
    assert!(bn.body.contains("যেখানে থেমেছিলেন, সেখান থেকেই"));
}

#[tokio::test]
async fn admins_write_the_numbers_the_detail_rows_and_the_call_to_action() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let form_page = app.get("/admin/landing", Some(&cookie)).await;
    for field in [
        "stat_3_value[en]",
        "stat_0_label[bn]",
        "details_title[en]",
        "detail_2_point_2[en]",
        "detail_0_image_url",
        "detail_0_image_alt[en]",
        "cta_title[en]",
        "cta_text[bn]",
    ] {
        assert!(
            form_page.body.contains(&format!(r#"name="{field}""#)),
            "the form misses {field}"
        );
    }
    for switch in ["show_steps", "show_stats", "show_details", "show_cta"] {
        assert!(
            form_page.body.contains(&format!(r#"name="{switch}""#)),
            "no switch {switch}"
        );
    }

    let saved = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("stat_0_value[en]", "10k"),
                ("stat_0_label[en]", "budgets planned"),
                ("details_title[en]", "Why families use it"),
                ("detail_0_title[en]", "Shared budgets"),
                ("detail_0_text[en]", "Plan the month together."),
                ("detail_0_point_0[en]", "Invite your family"),
                ("detail_0_point_2[en]", "See who spent what"),
                ("detail_0_image_url", IMAGE),
                ("detail_0_image_alt[en]", "A shared budget"),
                ("cta_title[en]", "Try it this month"),
                ("cta_text[en]", "Free for a month."),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Saved."), "{}", saved.body);

    let page = app.get("/", None).await;
    let numbers = section(&page.body, "numbers");
    assert!(numbers.contains("10k") && numbers.contains("budgets planned"));
    assert!(
        !numbers.contains("platforms"),
        "written numbers replace the built-in ones"
    );
    let why = section(&page.body, "why");
    assert!(why.contains("Why families use it"));
    assert!(why.contains("Shared budgets") && why.contains("Plan the month together."));
    let invite = why.find("Invite your family").unwrap();
    let who = why.find("See who spent what").unwrap();
    assert!(
        invite < who,
        "points keep their order; the empty one is left out"
    );
    assert!(why.contains(&format!(r#"src="{IMAGE}" alt="A shared budget""#)));
    assert!(!why.contains("Pick up where you left off"));
    let cta = section(&page.body, "get-started");
    assert!(cta.contains("Try it this month") && cta.contains("Free for a month."));
}

#[tokio::test]
async fn a_detail_row_with_a_picture_needs_its_description() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let refused = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("detail_0_title[en]", "Shared budgets"),
                ("detail_0_text[en]", "Plan together."),
                ("detail_0_image_url", "http://cdn.example.com/a.png"),
                ("stat_0_value[en]", "10k"),
            ]),
            Some(&cookie),
            true,
        )
        .await;

    assert!(!refused.body.contains("Saved."));
    assert!(
        refused.body.contains("Shared budgets"),
        "the text stays in the form"
    );
    let page = app.get("/", None).await;
    assert!(
        page.body.contains("Pick up where you left off"),
        "nothing was saved"
    );
}

#[tokio::test]
async fn each_new_section_can_be_left_off_the_page() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let saved = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("show_steps", "0"),
                ("show_stats", "0"),
                ("show_details", "0"),
                ("show_cta", "0"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let page = app.get("/", None).await;
    for id in ["numbers", "why", "how-it-works", "get-started"] {
        assert!(
            !page.body.contains(&format!(r#"id="{id}""#)),
            "{id} is still shown"
        );
    }
    assert!(page.body.contains(r#"id="features""#), "the rest stays");

    // A ticked switch sends 0 then 1: the last one counts.
    app.post_form(
        "/admin/landing/save",
        &form(&[("revision", "1"), ("show_cta", "0"), ("show_cta", "1")]),
        Some(&cookie),
        true,
    )
    .await;
    let page = app.get("/", None).await;
    assert!(page.body.contains(r#"id="get-started""#));
    assert!(
        page.body.contains(r#"id="numbers""#),
        "a switch missing from the form counts as shown"
    );
}

#[tokio::test]
async fn numbers_and_detail_rows_move_like_features() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let fields = [
        ("revision", "0"),
        ("stat_0_value[en]", "First value"),
        ("stat_1_value[en]", "Second value"),
        ("detail_0_title[en]", "First row"),
        ("detail_1_title[en]", "Second row"),
    ];

    let moved_row = app
        .post_form(
            "/admin/landing/move",
            &form(&[&fields[..], &[("move", "detail-0-down")]].concat()),
            Some(&cookie),
            true,
        )
        .await;
    let moved_number = app
        .post_form(
            "/admin/landing/move",
            &form(&[&fields[..], &[("move", "stat-1-up")]].concat()),
            Some(&cookie),
            true,
        )
        .await;

    let before = |body: &str, first: &str, second: &str| {
        body.find(first).unwrap() < body.find(second).unwrap()
    };
    assert!(before(&moved_row.body, "Second row", "First row"));
    assert!(before(&moved_number.body, "Second value", "First value"));
    assert!(moved_row.body.contains("Save to keep the new order."));
}

#[tokio::test]
async fn the_top_of_the_page_says_what_the_app_runs_on() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;

    let before = app.get("/", None).await;
    let bangla = app.get("/bn", None).await;
    let saved = app
        .post_form(
            "/admin/landing/save",
            &form(&[
                ("revision", "0"),
                ("hero_note[en]", "Android 9 or later · Free"),
            ]),
            Some(&cookie),
            true,
        )
        .await;
    let after = app.get("/", None).await;

    assert!(
        before
            .body
            .contains("Android 7.0 or later · iOS 18.2 or later · Desktop and web")
    );
    assert!(bangla.body.contains("অ্যান্ড্রয়েড ৭.০ বা পরের"));
    assert!(
        saved.body.contains(r#"name="hero_note[en]""#),
        "a field in the form"
    );
    assert!(after.body.contains("Android 9 or later · Free"));
}
