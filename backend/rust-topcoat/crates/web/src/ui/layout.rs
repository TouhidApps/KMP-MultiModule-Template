use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, component, view},
};

use crate::{
    state::state,
    static_files::{HTMX_URL, LOGO_URL, STYLESHEET_URL},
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
    /// `hreflang` links. Empty for pages in one language.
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
    /// A public page shown inside the admin: its links open nothing.
    #[default]
    preview: bool,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let site = &state(cx).site;
    let full_title = format!("{title} · {}", site.app_name);
    let canonical = seo.map(|seo| format!("{}{}", site.base_url, seo.path));
    let image = format!("{}{LOGO_URL}", site.base_url);

    Ok(view! {
        <!DOCTYPE html>
        <html lang=(lang.unwrap_or("en")) class="h-full scroll-smooth bg-slate-50">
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
                    <meta name="robots" content="index, follow">
                    <meta name="description" content=(seo.description)>
                    <link rel="canonical" href=(canonical.as_str())>
                    <meta property="og:type" content="website">
                    <meta property="og:site_name" content=(site.app_name.as_str())>
                    <meta property="og:title" content=(full_title.as_str())>
                    <meta property="og:description" content=(seo.description)>
                    <meta property="og:url" content=(canonical.as_str())>
                    <meta property="og:image" content=(image.as_str())>
                    <meta name="twitter:card" content="summary">
                    for (language, path) in seo.alternates {
                        <link rel="alternate" hreflang=(language.as_str()) href=(format!("{}{path}", site.base_url))>
                    }
                } else {
                    // The admin panel and account pages must never be indexed.
                    <meta name="robots" content="noindex, nofollow">
                }
                <link rel="icon" type="image/svg+xml" href=(LOGO_URL)>
                <link rel="stylesheet" href=(STYLESHEET_URL)>
                if seo.is_none() {
                    <script src=(HTMX_URL) defer=""></script>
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
