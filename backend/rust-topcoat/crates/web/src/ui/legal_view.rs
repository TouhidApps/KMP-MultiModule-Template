//! The Privacy policy and Terms on the website: the version in effect, an
//! older version, or the built-in template text when none is published.

use app_core::locale::Locale;
use app_domain::legal::{LegalDocType, LegalDocument, LegalVersion};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{View, component, view},
};

use super::{Seo, prose, site_page};
use crate::{app::_site, http::ResultExt, state::state};

/// The page of the version in effect: `/privacy`, or `/bn/privacy`.
#[must_use]
pub fn legal_path(cx: &Cx, doc_type: LegalDocType, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        match doc_type {
            LegalDocType::Privacy => href!(_site::privacy::page).resolve(cx),
            LegalDocType::Terms => href!(_site::terms::page).resolve(cx),
        }
    } else {
        _site::lang_or_slug::page_path(cx, doc_type.as_str(), locale)
    }
}

/// The page of one published version: `/privacy/v/2`.
#[must_use]
pub fn legal_version_path(cx: &Cx, doc_type: LegalDocType, version: u32) -> String {
    match doc_type {
        LegalDocType::Privacy => _site::privacy::v::version::path(cx, version),
        LegalDocType::Terms => _site::terms::v::version::path(cx, version),
    }
}

fn long_date(at: DateTime<Utc>) -> String {
    at.format("%-d %B %Y").to_string()
}

/// Each language `shown` is written in, with its page.
fn translations(cx: &Cx, shown: &LegalVersion) -> Vec<(Locale, String)> {
    state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|other| shown.body.exact(other.as_str()).is_some())
        .map(|other| (other.clone(), legal_path(cx, shown.doc_type, other)))
        .collect()
}

/// Every version that has taken effect: (label, path, is `shown`).
fn history(cx: &Cx, document: &LegalDocument, shown: &LegalVersion) -> Vec<(String, String, bool)> {
    let now = state(cx).legal.now();
    document
        .published
        .iter()
        .filter(|version| version.effective_at.is_some_and(|at| at <= now))
        .map(|version| {
            (
                format!(
                    "Version {} · from {}",
                    version.version,
                    version.effective_at.map(long_date).unwrap_or_default()
                ),
                legal_version_path(cx, document.doc_type, version.version),
                version.id == shown.id,
            )
        })
        .collect()
}

/// The version in effect in `locale`, or the built-in text when nothing is
/// published yet.
#[component]
pub async fn legal_or_builtin(
    cx: &Cx,
    doc_type: LegalDocType,
    locale: Locale,
    bare: bool,
) -> Result<impl View> {
    let document = state(cx).legal.document(doc_type).await.or_http()?;
    let current = document.current.clone();
    Ok(view! {
        if let Some(current) = current {
            legal_document(document: document, shown: current, locale: locale, bare: bare)
        } else {
            match doc_type {
                LegalDocType::Privacy => _site::privacy::builtin(bare: bare),
                LegalDocType::Terms => _site::terms::builtin(bare: bare),
            }
        }
    })
}

/// One published version: its text, dates, what comes next, and the list
/// of earlier versions.
#[component]
pub async fn legal_document(
    cx: &Cx,
    document: LegalDocument,
    shown: LegalVersion,
    locale: Locale,
    bare: bool,
) -> Result<impl View> {
    let app = state(cx);
    let locales = &app.site.locales;
    let doc_type = document.doc_type;
    let is_current = document
        .current
        .as_ref()
        .is_some_and(|current| current.id == shown.id);
    let language = app.legal.shown_locale(&shown, locale.as_str());
    let title = shown.title.get(&language, locales).to_owned();
    let body = shown.body.get(&language, locales).to_owned();
    let path = if is_current {
        legal_path(cx, doc_type, &language)
    } else {
        legal_version_path(cx, doc_type, shown.version)
    };
    let current_path = legal_path(cx, doc_type, locales.default_locale());
    let translations = if is_current {
        translations(cx, &shown)
    } else {
        Vec::new()
    };
    let alternates: Vec<(String, String)> = if translations.len() > 1 {
        translations
            .iter()
            .map(|(other, other_path)| (other.to_string(), other_path.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let effective = shown.effective_at.map(long_date).unwrap_or_default();
    let meta = format!("Version {} · in effect from {effective}", shown.version);
    let description = format!(
        "{} of {}, version {}.",
        doc_type.label(),
        app.site.app_name,
        shown.version
    );
    let upcoming = document
        .upcoming
        .clone()
        .filter(|_| is_current)
        .map(|next| {
            let summary = next.change_summary.get(&language, locales).to_owned();
            (
                format!(
                    "An updated version takes effect on {}.",
                    next.effective_at.map(long_date).unwrap_or_default()
                ),
                summary,
                legal_version_path(cx, doc_type, next.version),
            )
        });
    let history = history(cx, &document, &shown);

    Ok(view! {
        site_page(
            title: title.as_str(),
            seo: Seo { description: &description, path: &path, alternates: &alternates },
            lang: Some(language.as_str()),
            bare: bare,
            <article class="mx-auto max-w-3xl px-4 py-10 sm:px-6 sm:py-16" dir=(if language.is_rtl() { "rtl" } else { "auto" })>
                if !bare && translations.len() > 1 {
                    language_tabs(translations: translations, shown: language.clone())
                }
                <h1 class="text-3xl font-semibold tracking-tight sm:text-4xl">(title.as_str())</h1>
                <p class="mt-2 text-sm text-slate-500">(meta)</p>
                if !is_current {
                    <p class="mt-6 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-900">
                        "This is not the version in effect. "
                        <a href=(current_path.as_str()) class="font-medium underline">"Read the current one"</a>
                        "."
                    </p>
                }
                if let Some((when, summary, next_path)) = &upcoming {
                    <div class="mt-6 rounded-lg border border-brand-100 bg-brand-50 px-4 py-3 text-sm text-brand-900">
                        <p class="font-medium">(when.as_str())</p>
                        if !summary.is_empty() {
                            <p class="mt-1">(summary.as_str())</p>
                        }
                        <a href=(next_path.as_str()) class="mt-1 inline-block font-medium underline">"Read the new version"</a>
                    </div>
                }
                <div class="mt-8">prose(source: &body)</div>
                if !bare && history.len() > 1 {
                    version_list(history: history)
                }
            </article>
        )
    })
}

/// Links to the same version in each language it is written in.
#[component]
async fn language_tabs(
    cx: &Cx,
    translations: Vec<(Locale, String)>,
    shown: Locale,
) -> Result<impl View> {
    Ok(view! {
        <nav class="mb-6 flex flex-wrap gap-2 text-sm" aria-label="Languages">
            for (other, other_path) in &translations {
                if *other == shown {
                    <span class="rounded-full bg-brand-50 px-3 py-1 font-medium text-brand-700" aria-current="page">(other.native_name())</span>
                } else {
                    <a href=(other_path.as_str()) hreflang=(other.as_str()) lang=(other.as_str()) class="rounded-full px-3 py-1 text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50">(other.native_name())</a>
                }
            }
        </nav>
    })
}

/// Every version that has taken effect: (label, path, is this page).
#[component]
async fn version_list(cx: &Cx, history: Vec<(String, String, bool)>) -> Result<impl View> {
    Ok(view! {
        <section class="mt-12 border-t border-slate-200 pt-6">
            <h2 class="text-sm font-semibold text-slate-900">"All versions"</h2>
            <ul class="mt-3 space-y-2 text-sm">
                for (label, version_path, is_shown) in &history {
                    <li>
                        if *is_shown {
                            <span class="font-medium text-slate-900">(label.as_str()) " (this page)"</span>
                        } else {
                            <a href=(version_path.as_str()) class="text-brand-700 hover:underline">(label.as_str())</a>
                        }
                    </li>
                }
            </ul>
        </section>
    })
}
