//! Published pages ([`app_domain::pages`]) on the website.
//!
//! - `GET /{slug}`: the page in the default language (`/about`).
//! - `GET /{language}/{slug}` (`lang_or_slug/slug.rs`): another language
//!   (`/bn/about`). The default language's code (`/en/about`) works too, for
//!   the app, which always sends its language; its canonical URL is `/about`.
//! - `?view=app`: no site header or footer, for the app's in-app browser.
//!
//! The router only gives a path segment one name, so the first segment is
//! `lang_or_slug`: a slug here, a language below. Fixed paths (`/privacy`,
//! `/admin`) always win over it, and page slugs can never take them.

pub mod slug;

use app_core::locale::Locale;
use app_domain::pages::Page;
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    router::{href, module_param, page, query_params},
    view::{View, component, view},
};

use crate::{
    http::ResultExt,
    state::state,
    ui::{Seo, prose, site_page},
};

module_param!(pub lang_or_slug: String else not_found);

/// `?view=app` from the app's in-app browser.
#[query_params(error = bad_request)]
pub struct ViewQuery {
    view: Option<String>,
}

/// Whether the page was opened from the app (`?view=app`).
pub fn in_app_view(cx: &Cx) -> Result<bool> {
    Ok(query_params::<ViewQuery>(cx)?.view.as_deref() == Some("app"))
}

#[page]
pub async fn show(cx: &Cx) -> Result<impl View> {
    let slug = lang_or_slug(cx)?.clone();
    let app = state(cx);
    let page = app.pages.published(&slug).await.or_http()?;
    let locale = app.site.locales.default_locale().clone();
    let bare = in_app_view(cx)?;
    Ok(view! { cms_page(page: page, locale: locale, bare: bare) })
}

/// The site path of a page: `/about`, or `/bn/about` in another language.
#[must_use]
pub fn page_path(cx: &Cx, slug: &str, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        href!(show, lang_or_slug: slug.to_owned()).resolve(cx)
    } else {
        href!(slug::show, lang_or_slug: locale.to_string(), slug: slug.to_owned()).resolve(cx)
    }
}

/// "Updated 1 January 2026", in the page's language where we know it.
fn updated_label(locale: &Locale, at: DateTime<Utc>) -> String {
    let date = at.format("%-d %B %Y");
    match locale.as_str() {
        "bn" => format!("হালনাগাদ: {date}"),
        _ => format!("Updated {date}"),
    }
}

/// One page in one language. A missing translation shows the default
/// language's text, marked with that language, so it is never empty.
#[component]
pub async fn cms_page(cx: &Cx, page: Page, locale: Locale, bare: bool) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    // The language the text is really in (the default when not translated).
    let shown = if page.body.exact(locale.as_str()).is_some() {
        locale.clone()
    } else {
        locales.default_locale().clone()
    };
    let title = page.title.get(&shown, locales).to_owned();
    let description = match page.description.get(&shown, locales) {
        "" => title.clone(),
        text => text.to_owned(),
    };
    let body = page.body.get(&shown, locales).to_owned();
    let path = page_path(cx, &page.slug, &shown);
    // Only languages the page is really written in.
    let translations: Vec<(Locale, String)> = locales
        .all()
        .iter()
        .filter(|other| page.body.exact(other.as_str()).is_some())
        .map(|other| (other.clone(), page_path(cx, &page.slug, other)))
        .collect();
    let alternates: Vec<(String, String)> = if translations.len() > 1 {
        translations
            .iter()
            .map(|(other, path)| (other.to_string(), path.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let updated = updated_label(&shown, page.updated_at);

    Ok(view! {
        site_page(
            title: title.as_str(),
            seo: Seo { description: &description, path: &path, alternates: &alternates },
            lang: Some(shown.as_str()),
            bare: bare,
            <article class="mx-auto max-w-3xl px-4 py-10 sm:px-6 sm:py-16" dir=(if shown.is_rtl() { "rtl" } else { "auto" })>
                if !bare && translations.len() > 1 {
                    <nav class="mb-6 flex flex-wrap gap-2 text-sm" aria-label="Languages">
                        for (other, other_path) in &translations {
                            if *other == shown {
                                <span class="rounded-full bg-brand-50 px-3 py-1 font-medium text-brand-700" aria-current="page">(other.native_name())</span>
                            } else {
                                <a href=(other_path.as_str()) hreflang=(other.as_str()) lang=(other.as_str()) class="rounded-full px-3 py-1 text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50">(other.native_name())</a>
                            }
                        }
                    </nav>
                }
                <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(title.as_str())</h1>
                <p class="mt-2 text-sm text-slate-500">(updated)</p>
                <div class="mt-8">prose(source: &body)</div>
            </article>
        )
    })
}
