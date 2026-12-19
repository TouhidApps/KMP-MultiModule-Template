//! The Flowers demo of the KMP app (`feature/flowers`): the sample list the
//! demo site serves, at the same address and in the same shape, so the app
//! works against this backend with no change. Its pictures stay on the demo
//! site. Delete this module, its route in `lib.rs`, `assets/demo/` and its
//! line in `openapi::operations` along with the app's Flowers feature.

use schemars::JsonSchema;
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{HeaderValue, header::CONTENT_TYPE, route},
};

use crate::openapi::Operation;

/// The sample, as the demo site sends it.
const SAMPLE: &str = include_str!("../assets/demo/flowers.json");

/// What `GET /api/demo/jsondemoapi.php` answers (described for `openapi.json`;
/// the answer itself is [`SAMPLE`]).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FlowersSample {
    my_json_object: Vec<SampleFlower>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SampleFlower {
    id: i64,
    is_active: bool,
    name: String,
    details: String,
    img_data: SampleImage,
    /// Missing, `null` or empty in some items, on purpose: the app's mapper
    /// handles each case.
    attributes: Option<Vec<String>>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SampleImage {
    file_name: String,
    /// The picture is `base_url` + `file_name`, on the demo site.
    base_url: String,
}

#[route(GET "/api/demo/jsondemoapi.php")]
pub async fn flowers(
    cx: &Cx,
) -> Result<(
    [(topcoat::router::HeaderName, HeaderValue); 1],
    &'static str,
)> {
    let _ = cx;
    Ok((
        [(CONTENT_TYPE, HeaderValue::from_static("application/json"))],
        SAMPLE,
    ))
}

/// The demo route in `openapi.json`.
pub(crate) fn api_doc() -> Vec<Operation> {
    vec![
        Operation::get("/api/demo/jsondemoapi.php", "demo", "Flowers sample")
            .describe("The sample list of the app's Flowers demo, as the demo site serves it. Not in the envelope. `option=2` is sent by the app and ignored.")
            .query("option", "Sent by the app; ignored.")
            .answers_raw::<FlowersSample>(200),
    ]
}
