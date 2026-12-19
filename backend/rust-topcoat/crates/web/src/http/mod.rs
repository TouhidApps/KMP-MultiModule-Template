//! The one place where domain errors become HTTP responses, plus helpers
//! for htmx-aware responses.

mod api;
mod csv;
mod datetime_local;
mod error;
mod etag;
mod media_urls;
mod no_index;
mod request_log;
mod respond;

pub use api::{
    ApiError, ApiResult, Envelope, ErrorBody, api_error, api_error_with, bearer_token,
    installation_id, json_body,
};
pub use csv::{csv_document, push_row};
pub use datetime_local::{datetime_local_value, parse_datetime_local};
pub use error::{ResultExt, to_http};
pub use etag::{etag_of, not_modified};
pub use media_urls::{absolute_html, absolute_image, absolute_markdown};
pub use no_index::NoIndexOutsideProd;
pub use request_log::{RequestLog, route_label};
pub use respond::{fragment, html, navigate};
