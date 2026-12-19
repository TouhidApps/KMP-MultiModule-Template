//! The public website. `_site` is a route group: it adds no URL segment.
//!
//! - `GET /`, `GET /{language}`  the landing page (`/bn`)
//! - `GET /privacy`      privacy policy
//! - `GET /terms`        terms of service
//! - `GET /faq`          questions and answers (`faq.rs`)
//! - `GET /contact`      the contact form, `POST` sends it (`contact.rs`)
//! - `GET /cookies`, `POST /consent`  the cookie choice (`cookies.rs`, `consent.rs`)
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

pub mod consent;
pub mod contact;
pub mod cookies;
pub mod faq;
pub mod go;
pub mod lang_or_slug;
pub mod privacy;
pub mod terms;
pub mod theme;

use std::fmt::Write as _;

use app_core::{error::AppError, locale::Locale};
use app_domain::{
    legal::LegalDocType,
    web_analytics::{Client, PageView, Utm},
};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, HeaderValue, Method, Next, StatusCode,
        header::{
            CACHE_CONTROL, CONTENT_TYPE, ETAG, HOST, IF_NONE_MATCH, REFERER, USER_AGENT, VARY,
        },
        layer,
        request::{headers, method, uri},
        response::{IntoResponse, Response},
        route,
    },
    view::view,
};

use crate::{
    consent::consent,
    http::{ResultExt, html},
    state::state,
    static_files::{ICON_192_URL, ICON_512_URL},
    ui::{
        contact_form_on, contact_translations, faq_translations, landing_page,
        landing_translations, legal_path, legal_translations,
    },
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

/// `GET /`: what admins wrote on `/admin/landing`, in the default language.
/// `/bn` shows another language (`lang_or_slug.rs`).
#[route(GET)]
pub async fn home(cx: &Cx) -> Result<Response> {
    let locale = state(cx).site.locales.default_locale().clone();
    Box::pin(landing_response(cx, locale)).await
}

/// The landing page in `locale`, from memory ([`crate::landing_cache`]).
/// Browsers ask every time and get an empty `304` while it is unchanged.
pub(crate) async fn landing_response(cx: &Cx, locale: Locale) -> Result<Response> {
    let app = state(cx);
    let (answer, _) = consent(cx).await?;
    let theme = crate::theme::current(cx);
    let key = format!("{locale}|{}|{}", answer.key(), theme.as_str());
    let language = locale.clone();
    let page = Box::pin(app.landing_cache.page(&key, async move |data| {
        Box::pin(html(
            cx,
            view! { landing_page(data: data, locale: language) },
        ))
        .await
    }))
    .await?;
    // Hex digits in quotes: always a valid header.
    let etag = HeaderValue::from_str(&page.etag).unwrap_or(HeaderValue::from_static("\"\""));
    let cache = HeaderValue::from_static("no-cache");
    let vary = HeaderValue::from_static("Cookie, Sec-GPC");
    if header(cx, IF_NONE_MATCH.as_str()).is_some_and(|tags| page.matches(tags)) {
        return (
            StatusCode::NOT_MODIFIED,
            [(ETAG, etag), (CACHE_CONTROL, cache), (VARY, vary)],
        )
            .into_response(cx);
    }
    (
        [
            (ETAG, etag),
            (CACHE_CONTROL, cache),
            (VARY, vary),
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

fn text_file(content_type: &'static str, body: String) -> TextFile {
    (
        [(CONTENT_TYPE, HeaderValue::from_static(content_type))],
        body,
    )
}

/// PROD: lets crawlers index the public site only. The admin pages also
/// send `noindex`, which is what actually keeps them out of search results.
/// UAT: keeps crawlers out of everything (see also `NoIndexOutsideProd`).
#[route(GET "/robots.txt")]
pub async fn robots(cx: &Cx) -> Result<TextFile> {
    let app = state(cx);
    let body = if app.env.is_prod() {
        format!(
            "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /auth\nDisallow: /go/\n\nSitemap: {}/sitemap.xml\n",
            app.site.base_url
        )
    } else {
        "User-agent: *\nDisallow: /\n".to_owned()
    };
    Ok(text_file("text/plain; charset=utf-8", body))
}

/// One page in its languages, for the sitemap.
struct SitemapPage {
    /// `(language, path)`, the default language first when it has one.
    translations: Vec<(Locale, String)>,
    lastmod: Option<DateTime<Utc>>,
}

impl SitemapPage {
    /// A page in the default language only.
    fn one(cx: &Cx, path: String, lastmod: Option<DateTime<Utc>>) -> Self {
        let locale = state(cx).site.locales.default_locale().clone();
        Self {
            translations: vec![(locale, path)],
            lastmod,
        }
    }
}

/// The public pages, each with its translations (`hreflang`), so search
/// engines show people the page in their language.
#[route(GET "/sitemap.xml")]
pub async fn sitemap(cx: &Cx) -> Result<TextFile> {
    let app = state(cx);
    let base = &app.site.base_url;
    let mut urls = String::new();
    for page in sitemap_pages(cx).await? {
        let lastmod = page
            .lastmod
            .map(|at| format!("<lastmod>{}</lastmod>", at.format("%Y-%m-%d")))
            .unwrap_or_default();
        let mut links = String::new();
        if page.translations.len() > 1 {
            for (locale, path) in &page.translations {
                let _ = writeln!(
                    links,
                    "    <xhtml:link rel=\"alternate\" hreflang=\"{locale}\" href=\"{base}{path}\"/>"
                );
            }
            let default = &page.translations[0].1;
            let _ = writeln!(
                links,
                "    <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{base}{default}\"/>"
            );
        }
        for (_, path) in &page.translations {
            let _ = writeln!(
                urls,
                "  <url><loc>{base}{path}</loc>{lastmod}\n{links}  </url>"
            );
        }
    }
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" \
         xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n{urls}</urlset>\n"
    );
    Ok(text_file("application/xml; charset=utf-8", body))
}

async fn sitemap_pages(cx: &Cx) -> Result<Vec<SitemapPage>> {
    let app = state(cx);
    let landing = app.landing.current().await.or_http()?;
    let mut pages = vec![SitemapPage {
        translations: landing_translations(cx, &landing.content),
        lastmod: landing.updated_at,
    }];
    for doc_type in [LegalDocType::Privacy, LegalDocType::Terms] {
        let document = app.legal.document(doc_type).await.or_http()?;
        pages.push(match &document.current {
            Some(current) => SitemapPage {
                translations: legal_translations(cx, current),
                lastmod: current.effective_at,
            },
            None => SitemapPage::one(
                cx,
                legal_path(cx, doc_type, app.site.locales.default_locale()),
                None,
            ),
        });
    }
    let faqs = app.faqs.active().await.or_http()?;
    if !faqs.is_empty() {
        pages.push(SitemapPage {
            translations: faq_translations(cx, &faqs),
            lastmod: None,
        });
    }
    if contact_form_on(cx).await? {
        pages.push(SitemapPage {
            translations: contact_translations(cx),
            lastmod: None,
        });
    }
    for page in app.pages.list().await.or_http()? {
        if !page.published {
            continue;
        }
        let translations = app
            .site
            .locales
            .all()
            .iter()
            .filter(|locale| {
                page.languages
                    .iter()
                    .any(|language| language == locale.as_str())
            })
            .map(|locale| {
                (
                    locale.clone(),
                    lang_or_slug::page_path(cx, &page.slug, locale),
                )
            })
            .collect();
        pages.push(SitemapPage {
            translations,
            lastmod: Some(page.updated_at),
        });
    }
    Ok(pages)
}

/// Lets phones add the site to the home screen with the app's name and icon.
#[route(GET "/site.webmanifest")]
pub async fn web_manifest(cx: &Cx) -> Result<TextFile> {
    let site = &state(cx).site;
    let manifest = serde_json::json!({
        "name": site.app_name,
        "short_name": site.app_name,
        "start_url": "/",
        "scope": "/",
        "display": "standalone",
        "background_color": "#ffffff",
        "theme_color": "#4f46e5",
        "icons": [
            { "src": ICON_192_URL, "sizes": "192x192", "type": "image/png" },
            { "src": ICON_512_URL, "sizes": "512x512", "type": "image/png" },
            { "src": ICON_512_URL, "sizes": "512x512", "type": "image/png", "purpose": "maskable" },
        ],
    });
    Ok(text_file("application/manifest+json", manifest.to_string()))
}

/// `app-ads.txt` as written in Settings, or not found when it is empty.
#[route(GET "/app-ads.txt")]
pub async fn app_ads(cx: &Cx) -> Result<TextFile> {
    let settings = state(cx).settings.snapshot().await.or_http()?;
    let lines = settings
        .text(&app_domain::landing::settings::APP_ADS_TXT)
        .trim();
    if lines.is_empty() {
        return Err(AppError::NotFound).or_http();
    }
    let body = lines
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    Ok(text_file("text/plain; charset=utf-8", body))
}
