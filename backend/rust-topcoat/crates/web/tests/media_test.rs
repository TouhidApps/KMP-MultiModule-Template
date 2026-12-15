//! The media library (roadmap 2.5): uploads, the library pages, the picker,
//! "where used" and the app API's absolute image URLs.

mod common;

use app_core::{locale::Localized, pagination::PageRequest};
use app_domain::{
    auth::AdminStatus,
    banners::{BannerInput, Placement},
    media::{MediaFilter, MediaItem},
    notices::{NoticeInput, Severity},
    shared::Actor,
};
use common::{TestApp, VIEWER_EMAIL};
use http::{Method, StatusCode};

/// The smallest PNG header the upload check accepts.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

async fn library(app: &TestApp) -> Vec<MediaItem> {
    app.fakes
        .media_service()
        .list(&MediaFilter::default(), &PageRequest::default())
        .await
        .unwrap()
        .items
}

async fn seed_actor(app: &TestApp) -> Actor {
    app.fakes
        .add_admin("seed@example.com", AdminStatus::Active)
        .await
        .actor()
}

#[tokio::test]
async fn admins_upload_find_copies_edit_pick_and_delete() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    let banner = png(1200, 500);

    let uploaded = app
        .post_multipart(
            "/admin/media/upload",
            &[
                ("files", "summer-sale.png", &banner),
                ("files", "copy.png", &banner),
                ("files", "notes.txt", b"hello"),
            ],
            Some(&cookie),
        )
        .await;

    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.body);
    assert!(
        uploaded.body.contains("Added “summer-sale.png”."),
        "{}",
        uploaded.body
    );
    assert!(
        uploaded
            .body
            .contains("“copy.png” is already in the library as “summer sale”."),
        "{}",
        uploaded.body
    );
    assert!(uploaded.body.contains("“notes.txt” was not added"));
    assert!(uploaded.body.contains("hx-swap-oob"), "the grid refreshes");
    let items = library(&app).await;
    assert_eq!(items.len(), 1);
    let item = &items[0];
    let path = item.path();

    let grid = app.get("/admin/media?search=SUMMER", Some(&cookie)).await;
    let none = app
        .htmx_get("/admin/media/rows?search=winter", Some(&cookie))
        .await;
    let image = app.get(&path, None).await;
    let details = app
        .get(&format!("/admin/media/{}", item.id()), Some(&cookie))
        .await;
    assert!(grid.body.contains("summer sale") && grid.body.contains(&path));
    assert!(none.body.contains("No images match."));
    assert_eq!(image.status, StatusCode::OK);
    assert_eq!(image.bytes, banner);
    assert!(
        details.body.contains(&format!("![summer sale]({path})")),
        "Markdown to paste"
    );
    assert!(
        details.body.contains("http://localhost:3000/files/public/"),
        "full URL"
    );
    assert!(details.body.contains("Not used yet."));

    let saved = app
        .post_form(
            &format!("/admin/media/{}/save", item.id()),
            "title=Summer+sale&alt_text=Half+price+this+week&revision=1",
            Some(&cookie),
            true,
        )
        .await;
    let stale = app
        .post_form(
            &format!("/admin/media/{}/save", item.id()),
            "title=Lost&alt_text=&revision=1",
            Some(&cookie),
            true,
        )
        .await;
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    assert!(stale.body.contains("Someone else saved this image"));
    assert_eq!(library(&app).await[0].alt_text, "Half price this week");

    let deleted = app
        .post_form(
            &format!("/admin/media/{}/delete", item.id()),
            "",
            Some(&cookie),
            true,
        )
        .await;
    assert_eq!(deleted.header("hx-redirect"), Some("/admin/media"));
    assert_eq!(library(&app).await.len(), 0);
    assert_eq!(app.get(&path, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_picker_fills_an_image_field_with_a_library_path() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.post_multipart(
        "/admin/media/upload",
        &[("files", "logo.png", &png(64, 64))],
        Some(&cookie),
    )
    .await;
    let path = library(&app).await[0].path();

    let query = "input=tc-abc-en&name=image_url%5Ben%5D&label=Image+%28English%29";
    let grid_html = app
        .htmx_get(&format!("/admin/media/picker?{query}"), Some(&cookie))
        .await;
    let chosen = app
        .htmx_get(
            &format!("/admin/media/picker/pick?{query}&path={path}"),
            Some(&cookie),
        )
        .await;
    let outside = app
        .htmx_get(
            &format!("/admin/media/picker/pick?{query}&path=/files/private/x.png"),
            Some(&cookie),
        )
        .await;
    let injected = app
        .htmx_get(
            "/admin/media/picker?input=x%22%3E&name=a&label=b",
            Some(&cookie),
        )
        .await;
    assert!(
        grid_html.body.contains("hx-target=\"#tc-abc-en\""),
        "{}",
        grid_html.body
    );
    assert!(
        chosen.body.contains(&format!("value=\"{path}\"")),
        "{}",
        chosen.body
    );
    assert!(chosen.body.contains("name=\"image_url[en]\""));
    assert_eq!(outside.status, StatusCode::BAD_REQUEST);
    assert_eq!(injected.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn used_images_stay_and_the_app_gets_full_urls() {
    let app = TestApp::new().await;
    let cookie = app.sign_in().await;
    app.post_multipart(
        "/admin/media/upload",
        &[("files", "promo.png", &png(1200, 500))],
        Some(&cookie),
    )
    .await;
    let item = library(&app).await.remove(0);
    let path = item.path();
    let actor = seed_actor(&app).await;
    app.fakes
        .banners_service()
        .create(
            &actor,
            BannerInput {
                title: Localized::new().with("en", "Promo"),
                image_url: Localized::new().with("en", &path),
                link: String::new(),
                placement: Placement::HomeTop,
                priority: 50,
                platforms: Vec::new(),
                starts_at: None,
                ends_at: None,
                active: true,
            },
        )
        .await
        .expect("banners take library images");
    app.fakes
        .notices_service()
        .create(
            &actor,
            NoticeInput {
                title: Localized::new().with("en", "Sale"),
                body: Localized::new().with("en", &format!("See ![the sale]({path})")),
                image_url: path.clone(),
                severity: Severity::Info,
                platforms: Vec::new(),
                starts_at: None,
                ends_at: None,
                active: true,
            },
        )
        .await
        .expect("notices take library images, in the field and the text");
    app.fakes.media_usage.set(
        &path,
        vec![app_domain::media::MediaUse {
            used_in: app_domain::media::UsedIn::Banner,
            id: uuid::Uuid::nil(),
            label: "Promo".into(),
        }],
    );

    let details = app
        .get(&format!("/admin/media/{}", item.id()), Some(&cookie))
        .await;
    let refused = app
        .post_form(
            &format!("/admin/media/{}/delete", item.id()),
            "",
            Some(&cookie),
            true,
        )
        .await;
    let banners = app
        .api(Method::GET, "/api/v1/banners?platform=android", None, None)
        .await;
    let notices = app
        .api(Method::GET, "/api/v1/notices?platform=android", None, None)
        .await;

    assert!(details.body.contains("Where it is used") && details.body.contains("Promo"));
    assert!(
        details.body.contains("This image is used in 1 place."),
        "no delete button"
    );
    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "in use");
    assert_eq!(library(&app).await.len(), 1);
    let full = format!("http://localhost:3000{path}");
    assert_eq!(
        banners.json()["data"]["items"][0]["imageUrl"],
        full.as_str()
    );
    let notice = &notices.json()["data"]["items"][0];
    assert_eq!(notice["imageUrl"], full.as_str());
    assert_eq!(
        notice["bodyMd"],
        format!("See ![the sale]({full})").as_str()
    );
    assert!(
        notice["bodyHtml"]
            .as_str()
            .unwrap()
            .contains(&format!("<img src=\"{full}\" alt=\"the sale\"")),
        "{notice}"
    );
}

#[tokio::test]
async fn viewers_browse_but_cannot_change_the_library() {
    let app = TestApp::new().await;
    app.add_viewer().await;
    let cookie = app.sign_in_as(VIEWER_EMAIL).await;

    let page = app.get("/admin/media", Some(&cookie)).await;
    let upload = app
        .post_multipart(
            "/admin/media/upload",
            &[("files", "a.png", &png(8, 8))],
            Some(&cookie),
        )
        .await;

    assert_eq!(page.status, StatusCode::OK);
    assert!(!page.body.contains("Upload images"), "no upload form");
    assert_eq!(upload.status, StatusCode::FORBIDDEN);
    assert_eq!(library(&app).await.len(), 0);
}
