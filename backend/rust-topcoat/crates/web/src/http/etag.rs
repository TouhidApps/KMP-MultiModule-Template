//! Conditional GETs for cacheable API responses: an `ETag` from the content,
//! and `304 Not Modified` when the client already has it.

use app_domain::shared::sha256;
use topcoat::{
    context::Cx,
    router::{header::IF_NONE_MATCH, request::headers},
};

/// A strong entity tag (`"0a1b…"`, 24 hex digits) for the given parts.
#[must_use]
pub fn etag_of(parts: &[&str]) -> String {
    let digest = sha256(parts);
    let hex = digest[..12]
        .iter()
        .fold(String::with_capacity(24), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        });
    format!("\"{hex}\"")
}

/// `true` when the request's `If-None-Match` lists `etag` (or is `*`).
#[must_use]
pub fn not_modified(cx: &Cx, etag: &str) -> bool {
    headers(cx)
        .get_all(IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|tag| tag.trim().trim_start_matches("W/"))
        .any(|tag| tag == etag || tag == "*")
}
