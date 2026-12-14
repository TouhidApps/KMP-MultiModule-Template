//! `GET /files/{*key}`: an uploaded file.
//!
//! Public files are served to anyone and cached for a year (their URL never
//! changes content). Private files need the `expires` and `sig` that
//! `FilesService::url` adds; without a valid signature the answer is `404`,
//! the same as for a missing file, so nobody can probe for private files.
//!
//! Headers keep a file from ever acting as a web page: the stored type (never
//! guessed), `nosniff`, a CSP that allows nothing, and a download name.

use app_domain::files::Access;
use topcoat::{
    Result,
    context::Cx,
    router::{
        HeaderName, HeaderValue,
        error::not_found,
        header::{
            CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_SECURITY_POLICY, CONTENT_TYPE,
            X_CONTENT_TYPE_OPTIONS,
        },
        module_param, query_params, route,
    },
};

use crate::{http::ResultExt, state::state};

module_param!(*key);

#[query_params(error = bad_request)]
struct SignedQuery {
    expires: Option<i64>,
    sig: Option<String>,
}

type FileResponse = ([(HeaderName, HeaderValue); 5], Vec<u8>);

#[route(GET)]
pub async fn file(cx: &Cx) -> Result<FileResponse> {
    let path: Vec<&str> = key(cx).collect();
    let path = path.join("/");
    let query = query_params::<SignedQuery>(cx)?;
    let access = Access {
        signed: query.expires.zip(query.sig.as_deref()),
    };
    let Some(opened) = state(cx).files.open(&path, &access).await.or_http()? else {
        return Err(not_found().into());
    };

    let cache = if opened.file.visibility == app_domain::files::Visibility::Public {
        format!("public, max-age={}, immutable", opened.max_age)
    } else {
        format!("private, max-age={}", opened.max_age.max(0))
    };
    let header = |value: String| {
        HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static("inline"))
    };
    Ok((
        [
            (CONTENT_TYPE, header(opened.file.content_type.clone())),
            (CACHE_CONTROL, header(cache)),
            (X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
            (
                CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'"),
            ),
            (
                CONTENT_DISPOSITION,
                header(disposition(&opened.file.original_name)),
            ),
        ],
        opened.bytes,
    ))
}

/// `inline` with the original name: an ASCII fallback plus the UTF-8 form
/// (RFC 6266), so "ছবি.png" downloads with its real name.
fn disposition(name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .filter(|c| !matches!(c, '"' | '\\'))
        .collect();
    let encoded: String = name
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    format!("inline; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::disposition;

    #[test]
    fn download_names_are_safe_in_a_header() {
        assert_eq!(
            disposition("my photo.png"),
            "inline; filename=\"my photo.png\"; filename*=UTF-8''my%20photo.png"
        );
        assert_eq!(
            disposition("ছবি.png"),
            "inline; filename=\"___.png\"; filename*=UTF-8''%E0%A6%9B%E0%A6%AC%E0%A6%BF.png"
        );
    }
}
