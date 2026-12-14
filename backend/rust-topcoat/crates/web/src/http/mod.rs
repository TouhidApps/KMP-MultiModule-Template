//! The one place where domain errors become HTTP responses, plus helpers
//! for htmx-aware responses.

mod api;
mod error;
mod respond;

pub use api::{ApiError, ApiResult, Envelope, api_error, api_error_with, bearer_token, json_body};
pub use error::{ResultExt, to_http};
pub use respond::{fragment, navigate};
