//! The public website. `_site` is a route group: it adds no URL segment.
//!
//! - `GET /`             the landing page
//! - `GET /privacy`      privacy policy
//! - `GET /terms`        terms of service
//! - `GET /faq`          questions and answers (`faq.rs`)
//! - `GET /contact`      the contact form, `POST` sends it (`contact.rs`)
//! - `GET /{slug}`, `GET /{language}/{slug}`  published pages (`lang_or_slug.rs`)
//! - `GET /go/{store}`   counted link to an app store (`go/store.rs`)
//! - `GET /robots.txt`   lets crawlers in, keeps them out of `/admin` and `/auth`
//! - `GET /sitemap.xml`  the public pages
//!
//! Everything here is designed for phones first (see `ui/mod.rs`), uses no
//! JavaScript and is indexable. `count_view` counts the pages sent.
//!
//! Admins write the landing page on `/admin/landing`; its layout is in
//! `ui/landing_view.rs`.

pub mod contact;
pub mod faq;
pub mod go;
pub mod lang_or_slug;
pub mod privacy;
pub mod terms;

use std::fmt::Write as _;

use app_domain::web_analytics::{Client, PageView, Utm};
use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, HeaderValue, Method, Next, StatusCode,
        header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, HOST, IF_NONE_MATCH, REFERER, USER_AGENT},
        href, layer,
        request::{headers, method, uri},
        response::{IntoResponse, Response},
        route,
    },
    view::view,
};

use crate::{
    http::{ResultExt, html},
    state::state,
    ui::{contact_form_on, contact_translations, faq_translations, landing_page},
};

/// Counts every page the site sends to a browser
/// ([`app_domain::web_analytics`]). Adds nothing to the page: no script, no
/// cookie, and no waiting, as counts are saved later.
#[layer]
async fn count_view(cx: &Cx, body: Body, next: Next<'_>) -> Result<Response> {
    let response = next.run(cx, body).await?;
    // 304: the browser shows the copy it has.
    let shown = matches!(response.status(), StatusCode::OK | StatusCode::NOT_MODIFIED);
    if shown && method(cx) == Method::GET && is_visit(cx) {
        let own_host = header(cx, HOST.as_str()).unwrap_or_default();
        state(cx).web_analytics.page_viewed(
            &web_client(cx),
            &PageView {
                path: uri(cx).path(),
                referrer: header(cx, REFERER.as_str()),
                own_hosts: vec![own_host, &state(cx).site.base_url],
                utm: utm(uri(cx).query().unwrap_or_default()),
            },
        );
    }
    Ok(response)
}

fn header<'a>(cx: &'a Cx, name: &str) -> Option<&'a str> {
    headers(cx).get(name).and_then(|value| value.to_str().ok())
}

/// Not a page loaded ahead in case someone opens it, and not one shown
/// inside the app (`?view=app`), which is not a visit of the website.
fn is_visit(cx: &Cx) -> bool {
    header(cx, "sec-purpose").is_none() && !lang_or_slug::in_app_view(cx).unwrap_or(false)
}

/// The browser of this request, for [`app_domain::web_analytics`].
pub(crate) fn web_client(cx: &Cx) -> Client<'_> {
    Client {
        user_agent: header(cx, USER_AGENT.as_str()),
        opted_out: header(cx, "sec-gpc") == Some("1") || header(cx, "dnt") == Some("1"),
    }
}

/// The first value of each campaign parameter.
fn utm(query: &str) -> Utm {
    let value = |name: &str| {
        form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    Utm {
        source: value("utm_source"),
        medium: value("utm_medium"),
        campaign: value("utm_campaign"),
    }
}

/// `GET /`: what admins wrote on `/admin/landing`, in the default language,
/// from memory ([`crate::landing_cache`]). Browsers ask every time and get
/// an empty `304` while it is unchanged.
#[route(GET)]
pub async fn home(cx: &Cx) -> Result<Response> {
    let app = state(cx);
    let locale = app.site.locales.default_locale().clone();
    let language = locale.clone();
    let page = app
        .landing_cache
        .page(&locale, async move |data| {
            html(cx, view! { landing_page(data: data, locale: language) }).await
        })
        .await?;
    // Hex digits in quotes: always a valid header.
    let etag = HeaderValue::from_str(&page.etag).unwrap_or(HeaderValue::from_static("\"\""));
    let cache = HeaderValue::from_static("no-cache");
    if header(cx, IF_NONE_MATCH.as_str()).is_some_and(|tags| page.matches(tags)) {
        return (
            StatusCode::NOT_MODIFIED,
            [(ETAG, etag), (CACHE_CONTROL, cache)],
        )
            .into_response(cx);
    }
    (
        [
            (ETAG, etag),
            (CACHE_CONTROL, cache),
            (
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
        ],
        page.html.clone(),
    )
        .into_response(cx)
}

type TextFile = ([(topcoat::router::HeaderName, HeaderValue); 1], String);

/// Lets crawlers index the public site only. The admin pages also send
/// `noindex`, which is what actually keeps them out of search results.
#[route(GET "/robots.txt")]
pub async fn robots(cx: &Cx) -> Result<TextFile> {
    let base = &state(cx).site.base_url;
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /auth\nDisallow: /go/\n\nSitemap: {base}/sitemap.xml\n"
    );
    Ok((
        [(
            CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        )],
        body,
    ))
}

#[route(GET "/sitemap.xml")]
pub async fn sitemap(cx: &Cx) -> Result<TextFile> {
    let base = &state(cx).site.base_url;
    let mut urls = String::new();
    for path in [
        href!(home).resolve(cx),
        href!(privacy::page).resolve(cx),
        href!(terms::page).resolve(cx),
    ] {
        let _ = writeln!(urls, "  <url><loc>{base}{path}</loc></url>");
    }
    let app = state(cx);
    // The FAQ page, once per language any FAQ is written in.
    let faqs = app.faqs.active().await.or_http()?;
    if !faqs.is_empty() {
        for (_, path) in faq_translations(cx, &faqs) {
            let _ = writeln!(urls, "  <url><loc>{base}{path}</loc></url>");
        }
    }
    if contact_form_on(cx).await? {
        for (_, path) in contact_translations(cx) {
            let _ = writeln!(urls, "  <url><loc>{base}{path}</loc></url>");
        }
    }
    // Published pages, once per language they are written in.
    for page in app.pages.list().await.or_http()? {
        if !page.published {
            continue;
        }
        let lastmod = page.updated_at.format("%Y-%m-%d");
        for locale in app.site.locales.all() {
            if page
                .languages
                .iter()
                .any(|language| language == locale.as_str())
            {
                let path = lang_or_slug::page_path(cx, &page.slug, locale);
                let _ = writeln!(
                    urls,
                    "  <url><loc>{base}{path}</loc><lastmod>{lastmod}</lastmod></url>"
                );
            }
        }
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"
    );
    Ok((
        [(
            CONTENT_TYPE,
            HeaderValue::from_static("application/xml; charset=utf-8"),
        )],
        body,
    ))
}
