//! UAT stays out of search engines, whatever page a crawler finds.

use topcoat::{
    context::Cx,
    router::{
        Body, HeaderName, HeaderValue, Layer, LayerFuture, Next, Path, response::response_headers,
    },
};

use crate::state::state;

const X_ROBOTS_TAG: HeaderName = HeaderName::from_static("x-robots-tag");

/// Outside PROD, answers every request with `X-Robots-Tag: noindex,
/// nofollow`: it covers files and pages alike, even ones a link leaked.
/// `robots.txt` also asks crawlers not to come in, and pages say `noindex`.
pub struct NoIndexOutsideProd;

impl Layer for NoIndexOutsideProd {
    fn path(&self) -> Option<&Path> {
        None
    }

    fn handle<'a>(&'a self, cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
        if !state(cx).env.is_prod() {
            response_headers(cx)
                .append(X_ROBOTS_TAG, HeaderValue::from_static("noindex, nofollow"));
        }
        next.run(cx, body)
    }
}
