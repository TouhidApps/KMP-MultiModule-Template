//! The one place where domain errors become HTTP responses, plus helpers
//! for htmx-aware responses.

mod api;
mod csv;
mod error;
mod etag;
mod respond;

pub use api::{ApiError, ApiResult, Envelope, api_error, api_error_with, bearer_token, json_body};
pub use csv::{csv_document, push_row};
pub use error::{ResultExt, to_http};
pub use etag::{etag_of, not_modified};
pub use respond::{fragment, navigate};
