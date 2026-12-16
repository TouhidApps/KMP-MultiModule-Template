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
//! Edit the copy in this file to fit your app.

pub mod contact;
pub mod faq;
pub mod go;
pub mod lang_or_slug;
pub mod privacy;
pub mod terms;

use std::fmt::Write as _;

use app_domain::{
    app_status::{Platform, ReleasePolicy},
    web_analytics::{Client, PageView, Utm},
};
use topcoat::{
    Result,
    context::Cx,
    router::{
        Body, HeaderValue, Method, Next, StatusCode,
        header::{CONTENT_TYPE, HOST, REFERER, USER_AGENT},
        href, layer, page,
        request::{headers, method, uri},
        response::Response,
        route,
    },
    view::{View, component, view},
};

use self::go::store::store;
use crate::{
    http::ResultExt,
    state::state,
    ui::{
        CTA, SECONDARY_BUTTON, Seo, contact_form_on, contact_translations, faq_list,
        faq_translations, shown_faqs, site_page,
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

const FEATURES: [(&str, &str, &str); 6] = [
    (
        "📱",
        "Every platform",
        "One app for Android, iOS, desktop and the web, with the same features everywhere.",
    ),
    (
        "⚡",
        "Fast and native",
        "Built with Kotlin Multiplatform and Compose, so it feels at home on each device.",
    ),
    (
        "🌐",
        "Your language",
        "Use it in English or বাংলা. More languages are easy to add.",
    ),
    (
        "🔔",
        "Always up to date",
        "The app tells you when a new version is out, and when an update is required.",
    ),
    (
        "🛠️",
        "Honest about downtime",
        "Planned maintenance is announced in the app before it happens.",
    ),
    (
        "🔒",
        "Private by design",
        "Sign-in is secure and we only keep what the app needs to work.",
    ),
];

/// Questions shown on the landing page; the rest are on `/faq`.
const LANDING_FAQS: usize = 6;

#[page]
pub async fn home(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let app_name = app.site.app_name.as_str();
    let policies = app.app_status.release_policies().await.or_http()?;
    let description = format!(
        "{app_name} for Android, iOS, desktop and the web. Fast, private and always up to date."
    );

    Ok(view! {
        site_page(title: "Home", seo: Seo { description: &description, path: "/", alternates: &[] },
            hero(app_name: app_name)
            features()
            download(policies: &policies)
            faq_section()
        )
    })
}

#[component]
async fn hero(cx: &Cx, app_name: &str) -> Result<impl View> {
    Ok(view! {
        <section class="relative overflow-hidden bg-gradient-to-b from-brand-50 to-white">
            <div class="mx-auto grid max-w-6xl items-center gap-12 px-4 pt-12 pb-16 sm:px-6 sm:pt-20 lg:grid-cols-2 lg:pb-24">
                <div class="text-center lg:text-left">
                    <p class="inline-flex rounded-full bg-white px-3 py-1 text-xs font-medium text-brand-700 ring-1 ring-brand-100">
                        "Android · iOS · Desktop · Web"
                    </p>
                    <h1 class="mt-5 text-4xl leading-tight font-semibold tracking-tight text-slate-900 sm:text-5xl lg:text-6xl">
                        (app_name) <span class="text-brand-600">" in your pocket"</span>
                    </h1>
                    <p class="mx-auto mt-5 max-w-xl text-base leading-7 text-slate-600 sm:text-lg lg:mx-0">
                        "Everything you need, on every device you use. Fast, private and always up to date."
                    </p>
                    <div class="mt-8 flex flex-col gap-3 sm:flex-row sm:justify-center lg:justify-start">
                        <a href="#download" class=(CTA)>"Download the app"</a>
                        <a href="#features" class=(SECONDARY_BUTTON)>"See what it does"</a>
                    </div>
                </div>
                phone_mockup(app_name: app_name)
            </div>
        </section>
    })
}

/// A phone drawn with CSS: no image to download, sharp on every screen.
#[component]
async fn phone_mockup(cx: &Cx, app_name: &str) -> Result<impl View> {
    Ok(view! {
        <div class="mx-auto w-56 sm:w-64 lg:w-72" aria-hidden="true">
            <div class="rounded-[2.5rem] bg-slate-900 p-2.5 shadow-2xl ring-1 ring-slate-900/10">
                <div class="overflow-hidden rounded-[2rem] bg-white">
                    <div class="flex items-center justify-between bg-brand-600 px-5 pt-6 pb-5 text-white">
                        <span class="text-sm font-semibold">(app_name)</span>
                        <span class="size-7 rounded-full bg-white/25"></span>
                    </div>
                    <div class="space-y-3 p-4">
                        <div class="rounded-xl bg-brand-50 p-3">
                            <div class="h-2.5 w-24 rounded bg-brand-200"></div>
                            <div class="mt-2 h-2 w-36 rounded bg-brand-100"></div>
                        </div>
                        for width in ["w-28", "w-20", "w-32", "w-24"] {
                            <div class="flex items-center gap-3 rounded-xl border border-slate-100 p-3">
                                <span class="size-8 shrink-0 rounded-lg bg-slate-100"></span>
                                <div class="space-y-1.5">
                                    <div class=(format!("h-2 rounded bg-slate-200 {width}"))></div>
                                    <div class="h-2 w-14 rounded bg-slate-100"></div>
                                </div>
                            </div>
                        }
                        <div class="rounded-xl bg-brand-600 py-2.5 text-center text-xs font-semibold text-white">"Get started"</div>
                    </div>
                </div>
            </div>
        </div>
    })
}

#[component]
async fn features(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        <section id="features" class="scroll-mt-20 py-16 sm:py-24">
            <div class="mx-auto max-w-6xl px-4 sm:px-6">
                section_heading(eyebrow: "Features", title: "Made for the way you use your phone")
                <div class="mt-10 grid gap-4 sm:grid-cols-2 lg:grid-cols-3 lg:gap-6">
                    for (icon, title, text) in FEATURES {
                        <div class="card-lift rounded-2xl border border-slate-200 bg-white p-6">
                            <span class="flex size-11 items-center justify-center rounded-xl bg-brand-50 text-xl" aria-hidden="true">(icon)</span>
                            <h3 class="mt-4 font-semibold">(title)</h3>
                            <p class="mt-2 text-sm leading-6 text-slate-600">(text)</p>
                        </div>
                    }
                </div>
            </div>
        </section>
    })
}

/// Store buttons. URLs come from the admin's App status page, so they are
/// set in one place, and the buttons lead there through `/go/{store}`,
/// which counts the click; a platform without a URL shows "Coming soon".
#[component]
async fn download(cx: &Cx, policies: &[ReleasePolicy]) -> Result<impl View> {
    let store_url = |platform: Platform| {
        policies
            .iter()
            .find(|policy| policy.platform == platform)
            .filter(|policy| !policy.store_url.is_empty())
            .map(|_| href!(go::store::go, store: platform.to_string()).resolve(cx))
    };
    let stores = [
        ("Get it on", "Google Play", store_url(Platform::Android)),
        ("Download on the", "App Store", store_url(Platform::Ios)),
    ];

    Ok(view! {
        <section id="download" class="scroll-mt-20 bg-slate-900 py-16 text-white sm:py-24">
            <div class="mx-auto max-w-6xl px-4 text-center sm:px-6">
                <h2 class="text-3xl font-semibold tracking-tight sm:text-4xl">"Get the app"</h2>
                <p class="mx-auto mt-4 max-w-xl text-slate-300">"Free on Android and iOS. Desktop and web versions use the same account."</p>
                <div class="mx-auto mt-10 grid max-w-md gap-3 sm:max-w-xl sm:grid-cols-2">
                    for (small, store, url) in &stores {
                        if let Some(url) = url {
                            <a href=(url.as_str()) rel="nofollow" class="flex min-h-14 flex-col items-center justify-center rounded-xl bg-white px-6 py-3 text-slate-900 hover:bg-slate-100">
                                <span class="text-xs">(*small)</span>
                                <span class="text-lg font-semibold">(*store)</span>
                            </a>
                        } else {
                            <div class="flex min-h-14 flex-col items-center justify-center rounded-xl px-6 py-3 ring-1 ring-white/20">
                                <span class="text-lg font-semibold text-slate-300">(*store)</span>
                                <span class="text-xs text-slate-400">"Coming soon"</span>
                            </div>
                        }
                    }
                </div>
            </div>
        </section>
    })
}

/// The first [`LANDING_FAQS`] active FAQs, and a link to `/faq` when there
/// are more. Hidden while there are none.
#[component]
async fn faq_section(cx: &Cx) -> Result<impl View> {
    let app = state(cx);
    let faqs = app.faqs.active().await.or_http()?;
    let more = faqs.len() > LANDING_FAQS;
    let items = shown_faqs(
        cx,
        &faqs[..faqs.len().min(LANDING_FAQS)],
        app.site.locales.default_locale(),
    );
    let all = href!(faq::page).resolve(cx);
    Ok(view! {
        if !items.is_empty() {
            <section id="faq" class="scroll-mt-20 py-16 sm:py-24">
                <div class="mx-auto max-w-3xl px-4 sm:px-6">
                    section_heading(eyebrow: "FAQ", title: "Questions and answers")
                    <div class="mt-10">faq_list(items: items)</div>
                    if more {
                        <p class="mt-6 text-center">
                            <a href=(all.as_str()) class="text-sm font-semibold text-brand-700 hover:underline">"See all questions →"</a>
                        </p>
                    }
                </div>
            </section>
        }
    })
}

#[component]
async fn section_heading(cx: &Cx, eyebrow: &str, title: &str) -> Result<impl View> {
    Ok(view! {
        <div class="mx-auto max-w-2xl text-center">
            <p class="text-sm font-semibold text-brand-600">(eyebrow)</p>
            <h2 class="mt-2 text-3xl font-semibold tracking-tight sm:text-4xl">(title)</h2>
        </div>
    })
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
