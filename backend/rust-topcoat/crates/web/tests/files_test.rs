//! Serving uploaded files through the real router.

mod common;

use app_domain::files::{
    SIGNED_URL_MINUTES, StoredFile, Upload, UploadPolicy, Uploader, Visibility,
};
use chrono::Duration;
use common::TestApp;
use http::StatusCode;

/// The smallest PNG header the upload checks accept.
fn png() -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(16u32.to_be_bytes());
    bytes.extend(8u32.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

async fn upload(app: &TestApp, name: &str, visibility: Visibility) -> StoredFile {
    app.fakes
        .files_service()
        .upload(
            Uploader::System,
            Upload {
                original_name: name.into(),
                bytes: png(),
                visibility,
            },
            &UploadPolicy::IMAGES,
            "file",
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn public_files_are_served_with_safe_headers_and_a_long_cache() {
    let app = TestApp::new().await;
    let file = upload(&app, "ছবি.png", Visibility::Public).await;

    let response = app.get(&format!("/files/{}", file.key), None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.bytes, png());
    assert_eq!(response.header("content-type"), Some("image/png"));
    assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(
        response.header("content-security-policy"),
        Some("default-src 'none'")
    );
    assert!(
        response
            .header("cache-control")
            .unwrap()
            .contains("immutable")
    );
    assert!(
        response
            .header("content-disposition")
            .unwrap()
            .contains("filename*=UTF-8''%E0%A6%9B")
    );
}

#[tokio::test]
async fn private_files_need_a_valid_unexpired_signature() {
    let app = TestApp::new().await;
    let file = upload(&app, "scan.png", Visibility::Private).await;
    let signed = app.fakes.files_service().url(&file);
    let tampered = signed.replace("sig=", "sig=x");

    let without = app.get(&format!("/files/{}", file.key), None).await;
    let with = app.get(&signed, None).await;
    let bad = app.get(&tampered, None).await;
    app.fakes
        .clock
        .advance(Duration::minutes(SIGNED_URL_MINUTES));
    let expired = app.get(&signed, None).await;

    assert_eq!(without.status, StatusCode::NOT_FOUND, "same as missing");
    assert_eq!(with.status, StatusCode::OK);
    assert_eq!(with.bytes, png());
    assert!(
        with.header("cache-control")
            .unwrap()
            .starts_with("private, max-age=")
    );
    assert_eq!(bad.status, StatusCode::NOT_FOUND);
    assert_eq!(expired.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn unknown_and_malformed_keys_are_not_found() {
    let app = TestApp::new().await;
    let id = uuid::Uuid::now_v7();

    let missing = app
        .get(&format!("/files/public/2026/12/{id}.png"), None)
        .await;
    let traversal = app.get("/files/public/..%2F..%2Fetc/passwd", None).await;

    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(traversal.status, StatusCode::NOT_FOUND);
}
