//! `GET /admin/backups/{backup_id}/download`: the copy itself, for the Owner.

use http_body_util::channel::Channel;
use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, Compression, HeaderValue,
        header::{
            CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE,
            X_CONTENT_TYPE_OPTIONS,
        },
        module_param,
        response::Response,
        route,
    },
};
use uuid::Uuid;

use crate::{auth::signed_in, http::ResultExt, state::state};

module_param!(pub backup_id: Uuid else not_found);

/// Sends the copy part by part, at the speed of the client. It is compressed
/// already.
#[route(GET "./download", with(Compression::disable()))]
pub async fn download(cx: &Cx) -> Result<Response> {
    let backups = state(cx).backups.clone();
    let actor = signed_in(cx).actor();
    let (backup, size) = backups.open(&actor, *backup_id(cx)?).await.or_http()?;
    let name = format!("attachment; filename=\"{}\"", backup.file_name());

    let (mut sender, body) = Channel::<_, std::io::Error>::new(1);
    tokio::spawn(async move {
        let mut sent = 0;
        while sent < size {
            match backups.read_part(&backup, size, sent).await {
                Ok(part) if !part.is_empty() => {
                    sent += part.len() as u64;
                    // The client went away.
                    if sender.send_data(part.into()).await.is_err() {
                        return;
                    }
                }
                Ok(_) => break,
                Err(error) => {
                    tracing::error!(%error, "a backup could not be read to the end");
                    break;
                }
            }
        }
        if sent < size {
            // Breaks the connection, so the browser shows a failed download
            // and not a short file.
            sender.abort(std::io::ErrorKind::UnexpectedEof.into());
        }
    });

    let mut response = Response::new(Body::new(body));
    let headers = response.headers_mut();
    for (header, value) in [
        (CONTENT_TYPE, "application/octet-stream"),
        (CACHE_CONTROL, "no-store"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        headers.insert(header, HeaderValue::from_static(value));
    }
    headers.insert(CONTENT_LENGTH, HeaderValue::from(size));
    let name = HeaderValue::from_str(&name).expect("ASCII file name");
    headers.insert(CONTENT_DISPOSITION, name);
    Ok(response)
}
