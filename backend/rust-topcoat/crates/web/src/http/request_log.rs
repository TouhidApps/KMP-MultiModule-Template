//! Every request gets an ID, and no failure stays silent.

use std::{
    future::poll_fn,
    panic::{AssertUnwindSafe, catch_unwind},
    task::Poll,
};

use app_core::error::AppError;
use app_infrastructure::telemetry::request_span;
use topcoat::{
    Error, Result,
    context::Cx,
    router::{
        Body, HeaderName, HeaderValue, Layer, LayerFuture, Next, Path, StatusCode,
        error::{
            BadRequestError, ContentTooLargeError, ForbiddenError, InternalServerError,
            MethodNotAllowedError, NotFoundError, RedirectError, RewriteError, SeeOther,
            ServiceUnavailableError, TooManyRequestsError, UnauthorizedError,
        },
        request::{headers, method, uri},
        response::{IntoResponse, Response, response_headers},
        try_route,
    },
};
use tracing::Instrument;
use uuid::Uuid;

use super::api_error_with;

const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// The outermost layer:
///
/// - takes the request's ID from `X-Request-Id` when it is a UUID (the app
///   and proxies send one), else makes one, and answers with it;
/// - puts that ID on everything logged during the request
///   ([`request_span`]);
/// - logs errors nothing else logged, and answers failures and panics with
///   the ID, so a user can quote it.
pub struct RequestLog;

impl Layer for RequestLog {
    fn path(&self) -> Option<&Path> {
        None
    }

    fn handle<'a>(&'a self, cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
        let id = request_id(cx);
        if let Ok(value) = HeaderValue::from_str(&id.to_string()) {
            response_headers(cx).append(REQUEST_ID, value);
        }
        let route = route_of(cx);
        let span = request_span(id, method(cx).as_str(), &route);
        Box::pin(answer(cx, id, next.run(cx, body)).instrument(span))
    }
}

fn request_id(cx: &Cx) -> Uuid {
    headers(cx)
        .get(REQUEST_ID)
        .and_then(|value| value.to_str().ok())
        .and_then(|id| Uuid::parse_str(id.trim()).ok())
        .unwrap_or_else(Uuid::now_v7)
}

fn route_of(cx: &Cx) -> String {
    try_route(cx).map_or_else(
        || "(no route)".to_owned(),
        |route| pattern(route.path().as_str()),
    )
}

/// `GET /api/v1/pages/{slug}`: the same for every slug.
#[must_use]
pub fn route_label(cx: &Cx) -> String {
    format!("{} {}", method(cx), route_of(cx))
}

/// The route without its `(group)` segments, which are not in the address.
fn pattern(path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty() && !segment.starts_with('('))
        .collect();
    format!("/{}", segments.join("/"))
}

async fn answer(cx: &Cx, id: Uuid, mut handler: LayerFuture<'_>) -> Result<Response> {
    let outcome = poll_fn(|task| {
        // After a panic the handler is never polled again, and the request's
        // context goes away with the answer.
        match catch_unwind(AssertUnwindSafe(|| handler.as_mut().poll(task))) {
            Ok(Poll::Ready(result)) => Poll::Ready(Some(result)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(_) => Poll::Ready(None),
        }
    })
    .await;
    match outcome {
        // The panic hook logged it.
        None => failed(cx, id),
        Some(Err(error)) if error.downcast_ref::<InternalServerError>().is_some() => {
            // `http::to_http` logged it.
            failed(cx, id)
        }
        Some(Err(error)) if !is_an_answer(&error) => {
            tracing::error!(error = %format!("{error:#}"), "request failed");
            failed(cx, id)
        }
        Some(result) => result,
    }
}

/// Errors that are a normal answer: not found, sign in first, go there.
/// Topcoat turns every other one into a 500.
fn is_an_answer(error: &Error) -> bool {
    macro_rules! is_one_of {
        ($($kind:ty),+ $(,)?) => {
            $(error.downcast_ref::<$kind>().is_some())||+
        };
    }
    is_one_of!(
        BadRequestError,
        ContentTooLargeError,
        ForbiddenError,
        MethodNotAllowedError,
        NotFoundError,
        RedirectError,
        RewriteError,
        SeeOther,
        ServiceUnavailableError,
        TooManyRequestsError,
        UnauthorizedError,
    )
}

/// The API gets its usual error body; its ID is in the header.
fn failed(cx: &Cx, id: Uuid) -> Result<Response> {
    if uri(cx).path().starts_with("/api/") {
        // Not `api_error`: that would log it a second time.
        let error = AppError::internal("");
        return api_error_with(
            StatusCode::INTERNAL_SERVER_ERROR,
            error.code(),
            &error.public_message(),
        )
        .into_response(cx);
    }
    let text = format!("Something went wrong. Please try again.\n\nRequest ID: {id}");
    (StatusCode::INTERNAL_SERVER_ERROR, text).into_response(cx)
}

#[cfg(test)]
mod tests {
    use http::Request;
    use topcoat::router::{
        Method, RouteFn, RouteFuture, Router,
        error::{internal_server_error, not_found},
        to_bytes,
    };

    use super::*;

    const SENT: &str = "8f0e6f9c-2f53-4c8e-9d7a-5a1b2c3d4e5f";

    fn breaks(_cx: &Cx, _body: Body) -> RouteFuture<'_> {
        Box::pin(async { Err(std::io::Error::other("secret detail").into()) })
    }
    fn panics(_cx: &Cx, _body: Body) -> RouteFuture<'_> {
        Box::pin(async { panic!("secret detail") })
    }
    fn logged(_cx: &Cx, _body: Body) -> RouteFuture<'_> {
        Box::pin(async { Err(internal_server_error(std::io::Error::other("x")).into()) })
    }
    fn missing(_cx: &Cx, _body: Body) -> RouteFuture<'_> {
        Box::pin(async { Err(not_found().into()) })
    }

    async fn get(path: &str, id: Option<&str>) -> (StatusCode, String, String) {
        let router = Router::builder()
            .route(RouteFn::new(Method::GET, "/breaks", breaks))
            .route(RouteFn::new(Method::GET, "/panics", panics))
            .route(RouteFn::new(Method::GET, "/logged", logged))
            .route(RouteFn::new(Method::GET, "/missing", missing))
            .route(RouteFn::new(Method::GET, "/api/panics", panics))
            .layer(RequestLog)
            .build();
        let mut request = Request::builder().uri(path);
        if let Some(id) = id {
            request = request.header("x-request-id", id);
        }
        let response = router.handle(request.body(Body::empty()).unwrap()).await;
        let id = response.headers()["x-request-id"].to_str().unwrap().into();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, id, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn every_failure_answers_with_its_id_and_no_details() {
        for path in ["/breaks", "/panics", "/logged"] {
            let (status, id, body) = get(path, Some(SENT)).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{path}");
            assert_eq!(id, SENT);
            assert!(body.ends_with(&format!("Request ID: {SENT}")), "{body}");
            assert!(!body.contains("secret"), "{body}");
        }
        let (status, _, body) = get("/api/panics", None).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(body.contains(r#""code":"internal""#), "{body}");
    }

    #[tokio::test]
    async fn other_answers_stay_and_odd_ids_are_replaced() {
        for path in ["/missing", "/no-such-page"] {
            let (status, id, _) = get(path, Some("<script>")).await;
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert!(Uuid::parse_str(&id).is_ok(), "{id}");
        }
    }

    #[test]
    fn route_groups_are_not_in_the_pattern() {
        assert_eq!(pattern("/(site)/{slug}"), "/{slug}");
        assert_eq!(pattern("/(site)"), "/");
        assert_eq!(pattern(""), "/");
    }
}
