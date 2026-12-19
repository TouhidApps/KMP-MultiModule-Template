use app_domain::landing::settings::is_google_analytics_id;
use topcoat::{
    Result,
    context::Cx,
    view::{Child, Unescaped, View, component, view},
};

use crate::{
    state::state,
    static_files::{
        ADMIN_JS_URL, HTMX_URL, ICON_180_URL, LOGO_URL, SHARE_HEIGHT, SHARE_URL, SHARE_WIDTH,
        STYLESHEET_URL,
    },
};

/// Search-engine details for a public page. Pages without it are `noindex`.
#[derive(Debug, Clone, Copy)]
pub struct Seo<'a> {
    /// One or two sentences, shown under the title in search results.
    pub description: &'a str,
    /// The page's path, e.g. `/privacy`. Joined to `APP_BASE_URL` for the
    /// canonical URL, so duplicates (query strings, other hosts) count as one.
    pub path: &'a str,
    /// The same page in other languages, as `(language, path)`, for
    /// `hreflang` links, the default language first. Empty for pages in one
    /// language.
    pub alternates: &'a [(String, String)],
}

/// The HTML document: `<head>`, stylesheet and the page body.
///
/// - Admin and account pages (no `seo`): `noindex`, with htmx.
/// - Public pages (`seo`): indexable, with a description, canonical URL and
///   Open Graph tags for link previews; no JavaScript at all, so they load
///   fast on slow mobile networks.
#[component]
pub async fn document(
    cx: &Cx,
    title: &str,
    #[default] seo: Option<Seo<'_>>,
    /// The page's language; English when not given.
    #[default]
    lang: Option<&str>,
    /// The picture of link previews and its alt text; the template's own
    /// when not given.
    #[default]
    share_image: Option<(&str, &str)>,
    /// The landing page: the app's name comes first in the title.
    #[default]
    home: bool,
    /// A public page shown inside the admin: its links open nothing.
    #[default]
    preview: bool,
    /// A Google Analytics ID, given only when the visitor accepted
    /// analytics cookies ([`crate::consent`]).
    #[default]
    analytics_id: Option<&str>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let site = &state(cx).site;
    let indexable = state(cx).env.is_prod();
    let full_title = if home {
        format!("{} · {title}", site.app_name)
    } else {
        format!("{title} · {}", site.app_name)
    };
    let canonical = seo.map(|seo| format!("{}{}", site.base_url, seo.path));
    let absolute = |url: &str| {
        if url.starts_with('/') {
            format!("{}{url}", site.base_url)
        } else {
            url.to_owned()
        }
    };
    let (image, image_alt, own_image) = match share_image {
        Some((url, alt)) => (absolute(url), alt.to_owned(), false),
        None => (absolute(SHARE_URL), site.app_name.clone(), true),
    };

    Ok(view! {
        <!DOCTYPE html>
        // System, Light or Dark (crate::theme); styles/theme.css draws it.
        <html lang=(lang.unwrap_or("en")) data-theme=(crate::theme::current(cx).as_str()) class="h-full scroll-smooth bg-slate-50">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                // Colours the phone browser's address bar to match the brand.
                <meta name="theme-color" content="#4f46e5">
                // Reset links carry a token in the URL: never send it to other sites.
                <meta name="referrer" content="same-origin">
                if preview {
                    // The preview's frame blocks new windows.
                    <base target="_blank">
                }
                <title>(full_title.as_str())</title>
                if let (Some(seo), Some(canonical)) = (seo, &canonical) {
                    if indexable {
                        <meta name="robots" content="index, follow">
                    } else {
                        // UAT: the same tags, but out of search engines.
                        <meta name="robots" content="noindex, nofollow">
                    }
                    <meta name="description" content=(seo.description)>
                    <link rel="canonical" href=(canonical.as_str())>
                    <meta property="og:type" content="website">
                    <meta property="og:site_name" content=(site.app_name.as_str())>
                    <meta property="og:title" content=(full_title.as_str())>
                    <meta property="og:description" content=(seo.description)>
                    <meta property="og:url" content=(canonical.as_str())>
                    <meta property="og:image" content=(image.as_str())>
                    if own_image {
                        <meta property="og:image:width" content=(SHARE_WIDTH)>
                        <meta property="og:image:height" content=(SHARE_HEIGHT)>
                    }
                    if !image_alt.is_empty() {
                        <meta property="og:image:alt" content=(image_alt.as_str())>
                    }
                    <meta name="twitter:card" content="summary_large_image">
                    for (language, path) in seo.alternates {
                        <link rel="alternate" hreflang=(language.as_str()) href=(format!("{}{path}", site.base_url))>
                    }
                    // Visitors whose language the page is not written in
                    // get the default language, listed first.
                    if let Some((_, path)) = seo.alternates.first() {
                        <link rel="alternate" hreflang="x-default" href=(format!("{}{path}", site.base_url))>
                    }
                } else {
                    // The admin panel and account pages must never be indexed.
                    <meta name="robots" content="noindex, nofollow">
                }
                <link rel="icon" type="image/svg+xml" href=(LOGO_URL)>
                if seo.is_some() {
                    <link rel="apple-touch-icon" href=(ICON_180_URL)>
                    <link rel="manifest" href="/site.webmanifest">
                }
                <link rel="stylesheet" href=(STYLESHEET_URL)>
                if seo.is_none() {
                    <script src=(HTMX_URL) defer=""></script>
                    <script src=(ADMIN_JS_URL) defer=""></script>
                }
                if let Some(id) = analytics_id.filter(|id| is_google_analytics_id(id)) {
                    <script async="" src=(format!("https://www.googletagmanager.com/gtag/js?id={id}"))></script>
                    (Unescaped::new_unchecked(format!(
                        "<script>window.dataLayer=window.dataLayer||[];function gtag(){{dataLayer.push(arguments);}}gtag('js',new Date());gtag('config','{id}');</script>"
                    )))
                }
            </head>
            <body class="h-full font-sans text-slate-900 antialiased" hx-boost=(seo.is_none().then_some("true"))>
                if seo.is_none() {
                    // Shown while htmx works (see "motion" in styles/app.css).
                    <div class="page-progress" aria-hidden="true"></div>
                }
                (child)
            </body>
        </html>
    })
}

/// Structured data for search engines (schema.org JSON-LD) as a `<script>`.
/// `<`, `>` and `&` are escaped, so no text in it can end the `<script>`.
#[must_use]
pub fn json_ld_script(data: &serde_json::Value) -> String {
    let safe = data
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026");
    format!("<script type=\"application/ld+json\">{safe}</script>")
}
