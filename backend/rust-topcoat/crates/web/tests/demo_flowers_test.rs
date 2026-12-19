//! The Flowers demo (`feature/flowers` in the app): the same sample list the
//! demo site serves, at the same address, so the app works against this
//! backend without a change.

mod common;

use common::TestApp;
use http::StatusCode;

#[tokio::test]
async fn the_app_gets_the_flowers_sample_at_the_demo_address() {
    let app = TestApp::new().await;

    let response = app.get("/api/demo/jsondemoapi.php?option=2", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header("content-type"), Some("application/json"));
    let body: serde_json::Value = serde_json::from_str(&response.body).unwrap();
    let flowers = body["myJsonObject"].as_array().expect("a list");
    assert_eq!(flowers.len(), 10);
    assert_eq!(flowers[0]["name"], "Colors");
    assert_eq!(
        flowers[0]["imgData"]["baseUrl"],
        "https://touhidapps.com/api/demo/"
    );
    assert!(
        flowers[1]["attributes"].is_null(),
        "keeps the cases the app's mapper handles"
    );
    assert!(flowers[4].get("attributes").is_none());
}
