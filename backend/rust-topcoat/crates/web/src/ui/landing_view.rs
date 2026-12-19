//! The landing page: what admins wrote ([`app_domain::landing`]) with the
//! store buttons and the first FAQs. `GET /` and the admin's preview both
//! show it, so the preview is the real page. It renders only the
//! [`LandingData`] it is given, so `/` can be kept in memory.

use app_core::locale::{Locale, Localized};
use app_domain::{
    app_status::{Platform, ReleasePolicy},
    faqs::Faq,
    landing::{
        Detail, Feature, LandingContent, LandingSection, Screenshot, Stat, Step, is_button_link,
    },
    shared::is_image_url,
};
use serde_json::json;
use topcoat::{
    Result,
    context::Cx,
    router::href,
    view::{Unescaped, View, component, view},
};

use super::{
    CTA, SECONDARY_BUTTON, Seo, SiteTexts, contact_path, faq_list, faq_path, json_ld_script,
    shown_faqs, site_page, site_texts,
};
use crate::{
    app::_site::{
        self,
        go::{self, store::store},
        lang_or_slug,
    },
    landing_cache::LandingData,
    state::state,
    static_files::{LOGO_URL, SHARE_URL},
};

/// Questions shown on the landing page; the rest are on `/faq`.
const LANDING_FAQS: usize = 6;

/// Where the main button leads when admins set no address.
const DOWNLOAD: &str = "#download";

/// `/`, or `/bn` for another language.
#[must_use]
pub fn landing_path(cx: &Cx, locale: &Locale) -> String {
    if locale == state(cx).site.locales.default_locale() {
        href!(_site::home).resolve(cx)
    } else {
        href!(lang_or_slug::show, lang_or_slug: locale.to_string()).resolve(cx)
    }
}

/// The offered languages the page is written in (the built-in texts count),
/// with their address, the default language first.
#[must_use]
pub fn landing_translations(cx: &Cx, content: &LandingContent) -> Vec<(Locale, String)> {
    state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter(|locale| content.hero_title.exact(locale.as_str()).is_some())
        .map(|locale| (locale.clone(), landing_path(cx, locale)))
        .collect()
}

/// `data` in `locale`, each text falling back to the default language.
/// A language the page is not written in shows the default one, with that
/// language's address as canonical.
/// Addresses were checked on save; a preview is not saved, so an address that
/// would be refused is left out here.
#[component]
pub async fn landing_page(
    cx: &Cx,
    data: LandingData,
    locale: Locale,
    /// Inside the admin: links don't open.
    #[default]
    preview: bool,
) -> Result<impl View> {
    let site = &state(cx).site;
    let LandingData {
        content,
        policies,
        faqs,
        contact_form,
        ..
    } = data;
    let locale = if content.hero_title.exact(locale.as_str()).is_some() {
        locale
    } else {
        site.locales.default_locale().clone()
    };
    let texts = site_texts(locale.as_str());
    let path = landing_path(cx, &locale);
    let translations = landing_translations(cx, &content);
    let alternates: Vec<(String, String)> = if translations.len() > 1 {
        translations
            .into_iter()
            .map(|(other, path)| (other.to_string(), path))
            .collect()
    } else {
        Vec::new()
    };
    let text = |field: &Localized| field.get(&locale, &site.locales).to_owned();
    let announcement = text(&content.announcement);
    let announcement_link = Some(content.announcement_link.as_str())
        .filter(|link| is_button_link(link))
        .unwrap_or_default()
        .to_owned();
    let dir = if locale.is_rtl() { "rtl" } else { "ltr" };
    let features_title = text(&content.features_title);
    let steps_title = text(&content.steps_title);
    let details_title = text(&content.details_title);
    let screenshots_title = text(&content.screenshots_title);
    let closing_title = text(&content.closing_title);
    let closing_text = text(&content.closing_text);
    let seo_title = text(&content.seo_title);
    let description = text(&content.seo_description);
    let share_alt = text(&content.share_image_alt);
    let share_image = Some(content.share_image_url.as_str())
        .filter(|url| is_image_url(url))
        .map(str::to_owned);
    let structured = Unescaped::new_unchecked(json_ld_script(&structured_data(
        cx,
        &description,
        share_image.as_deref(),
        &content.screenshots,
        &policies,
    )));

    Ok(view! {
        site_page(
            title: seo_title.as_str(),
            home_page: true,
            share_image: share_image.as_deref().map(|url| (url, share_alt.as_str())),
            seo: Seo { description: &description, path: &path, alternates: &alternates },
            lang: Some(locale.as_str()),
            announcement: (!announcement.is_empty()).then_some((announcement.as_str(), announcement_link.as_str())),
            preview: preview,
            contact_form: Some(contact_form),
            <div dir=(dir)>
                hero(content: &content, locale: &locale, texts: texts)
                if content.shows(LandingSection::Stats) {
                    numbers(items: &content.stats, locale: &locale, texts: texts)
                }
                features(title: features_title.as_str(), items: &content.features, locale: &locale, texts: texts)
                if content.shows(LandingSection::Details) {
                    details(title: details_title.as_str(), items: &content.details, locale: &locale, texts: texts)
                }
                if content.shows(LandingSection::Steps) {
                    steps(title: steps_title.as_str(), items: &content.steps, locale: &locale, texts: texts)
                }
                screenshots(title: screenshots_title.as_str(), items: &content.screenshots, locale: &locale, texts: texts)
                download(title: closing_title.as_str(), text: closing_text.as_str(), policies: &policies, texts: texts)
                faq_section(faqs: &faqs, locale: &locale, texts: texts)
                if content.shows(LandingSection::Cta) {
                    call_to_action(content: &content, locale: &locale, contact_form: contact_form, texts: texts)
                }
            </div>
            (structured)
        )
    })
}

/// schema.org data: who makes the app, and where to get it. Questions are
/// marked up once, on `/faq`. Ratings and prices are left out: they must be
/// real.
fn structured_data(
    cx: &Cx,
    description: &str,
    share_image: Option<&str>,
    screenshots: &[Screenshot],
    policies: &[ReleasePolicy],
) -> serde_json::Value {
    let site = &state(cx).site;
    let home = format!("{}/", site.base_url);
    let absolute = |url: &str| {
        if url.starts_with('/') {
            format!("{}{url}", site.base_url)
        } else {
            url.to_owned()
        }
    };
    let stores: Vec<&ReleasePolicy> = [Platform::Android, Platform::Ios]
        .into_iter()
        .filter_map(|platform| {
            policies
                .iter()
                .find(|policy| policy.platform == platform && !policy.store_url.is_empty())
        })
        .collect();
    let mut app = json!({
        "@type": "MobileApplication",
        "name": site.app_name,
        "description": description,
        "url": home,
        "image": absolute(share_image.unwrap_or(SHARE_URL)),
        "publisher": { "@id": format!("{home}#organization") },
    });
    let pictures: Vec<String> = screenshots
        .iter()
        .filter(|screenshot| is_image_url(&screenshot.image_url))
        .map(|screenshot| absolute(&screenshot.image_url))
        .collect();
    if !pictures.is_empty() {
        app["screenshot"] = json!(pictures);
    }
    if !stores.is_empty() {
        app["operatingSystem"] = json!(
            stores
                .iter()
                .map(|policy| policy.platform.label())
                .collect::<Vec<_>>()
                .join(", ")
        );
        app["installUrl"] = json!(
            stores
                .iter()
                .map(|policy| policy.store_url.as_str())
                .collect::<Vec<_>>()
        );
    }
    json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "Organization",
                "@id": format!("{home}#organization"),
                "name": site.app_name,
                "url": home,
                "logo": absolute(LOGO_URL),
            },
            app,
        ],
    })
}

#[component]
async fn hero(
    cx: &Cx,
    content: &LandingContent,
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let site = &state(cx).site;
    let text = |field: &Localized| field.get(locale, &site.locales).to_owned();
    let label = text(&content.hero_label);
    let title = text(&content.hero_title);
    let subtitle = text(&content.hero_subtitle);
    let note = text(&content.hero_note);
    let button = text(&content.button_label);
    let button_link = Some(content.button_link.as_str())
        .filter(|link| is_button_link(link))
        .unwrap_or(DOWNLOAD);
    let image = Some(content.hero_image_url.as_str()).filter(|url| is_image_url(url));
    let image_alt = text(&content.hero_image_alt);
    Ok(view! {
        <section class="relative overflow-hidden bg-gradient-to-b from-brand-50 to-white">
            <div class="mx-auto grid max-w-6xl items-center gap-12 px-4 pt-12 pb-16 sm:px-6 sm:pt-20 lg:grid-cols-2 lg:pb-24">
                <div class="min-w-0 text-center lg:text-start">
                    <p class="inline-flex rounded-full bg-white px-3 py-1 text-xs font-medium text-brand-700 ring-1 ring-brand-100">
                        (label.as_str())
                    </p>
                    <h1 class="mt-5 text-4xl leading-tight font-semibold tracking-tight break-words text-slate-900 sm:text-5xl lg:text-6xl">
                        (title.as_str())
                    </h1>
                    <p class="mx-auto mt-5 max-w-xl text-base leading-7 text-slate-600 sm:text-lg lg:mx-0">
                        (subtitle.as_str())
                    </p>
                    <div class="mt-8 flex flex-col gap-3 sm:flex-row sm:justify-center lg:justify-start">
                        <a href=(button_link) class=(CTA)>(button.as_str())</a>
                        <a href="#features" class=(SECONDARY_BUTTON)>(texts.see_what_it_does)</a>
                    </div>
                    if !note.is_empty() {
                        <p class="mt-4 text-xs leading-5 text-slate-500">(note.as_str())</p>
                    }
                </div>
                if let Some(image) = image {
                    <img src=(image) alt=(image_alt.as_str()) fetchpriority="high" class="mx-auto max-h-[32rem] w-auto max-w-full rounded-2xl object-contain">
                } else {
                    phone_mockup(app_name: site.app_name.as_str(), get_started: texts.get_started)
                }
            </div>
        </section>
    })
}

/// A phone drawn with CSS: no image to download, sharp on every screen.
#[component]
async fn phone_mockup(cx: &Cx, app_name: &str, get_started: &str) -> Result<impl View> {
    Ok(view! {
        <div class="mx-auto w-56 sm:w-64 lg:w-72" aria-hidden="true">
            <div class="theme-fixed rounded-[2.5rem] bg-slate-900 p-2.5 shadow-2xl ring-1 ring-slate-900/10">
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
                        <div class="rounded-xl bg-brand-600 py-2.5 text-center text-xs font-semibold text-white">(get_started)</div>
                    </div>
                </div>
            </div>
        </div>
    })
}

#[component]
async fn features(
    cx: &Cx,
    title: &str,
    items: &[Feature],
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section id="features" class="scroll-mt-20 py-16 sm:py-24">
            <div class="mx-auto max-w-6xl px-4 sm:px-6">
                section_heading(eyebrow: texts.features, title: title)
                <div class="mt-10 grid gap-4 sm:grid-cols-2 lg:grid-cols-3 lg:gap-6">
                    for item in items {
                        <div class="card-lift rounded-2xl border border-slate-200 bg-white p-6">
                            <span class="flex size-11 items-center justify-center rounded-xl bg-brand-50 text-xl" aria-hidden="true">(item.icon.as_str())</span>
                            <h3 class="mt-4 font-semibold break-words">(item.title.get(locale, locales))</h3>
                            <p class="mt-2 text-sm leading-6 break-words text-slate-600">(item.text.get(locale, locales))</p>
                        </div>
                    }
                </div>
            </div>
        </section>
    })
}

/// The numbers band under the top of the page: a few short facts, the value
/// large. Hidden while there are none.
#[component]
async fn numbers(cx: &Cx, items: &[Stat], locale: &Locale, texts: &SiteTexts) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let columns = match items.len() {
        1 => "grid-cols-1",
        2 => "grid-cols-2",
        3 => "grid-cols-1 sm:grid-cols-3",
        _ => "grid-cols-2 lg:grid-cols-4",
    };
    Ok(view! {
        if !items.is_empty() {
            <section id="numbers" aria-label=(texts.at_a_glance) class="border-y border-slate-200 bg-white">
                <dl class=(format!("mx-auto grid max-w-6xl gap-8 px-4 py-10 text-center sm:px-6 sm:py-12 {columns}"))>
                    for item in items {
                        <div class="flex min-w-0 flex-col-reverse gap-1">
                            <dt class="text-sm leading-6 break-words text-slate-600">(item.label.get(locale, locales))</dt>
                            <dd class="text-4xl font-semibold tracking-tight break-words text-brand-700 sm:text-5xl">(item.value.get(locale, locales))</dd>
                        </div>
                    }
                </dl>
            </section>
        }
    })
}

/// "Why people choose it": rows that take turns left and right on wide
/// screens. A row with a picture lists its points under its text; one
/// without shows them in a card where the picture would be. Hidden while
/// there are none.
#[component]
async fn details(
    cx: &Cx,
    title: &str,
    items: &[Detail],
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let rows: Vec<DetailRow> = items
        .iter()
        .enumerate()
        .map(|(index, item)| DetailRow {
            title: item.title.get(locale, locales).to_owned(),
            text: item.text.get(locale, locales).to_owned(),
            points: item
                .points
                .iter()
                .map(|point| point.get(locale, locales).to_owned())
                .collect(),
            image: Some(item.image_url.clone()).filter(|url| is_image_url(url)),
            image_alt: item.image_alt.get(locale, locales).to_owned(),
            flipped: index % 2 == 1,
        })
        .collect();
    Ok(view! {
        if !rows.is_empty() {
            <section id="why" class="scroll-mt-20 py-16 sm:py-24">
                <div class="mx-auto max-w-6xl px-4 sm:px-6">
                    section_heading(eyebrow: texts.why_it, title: title)
                    <div class="mt-12 space-y-16 lg:mt-16 lg:space-y-24">
                        for row in &rows {
                            detail_row(row: row)
                        }
                    </div>
                </div>
            </section>
        }
    })
}

/// One row of [`details`], in the page's language.
struct DetailRow {
    title: String,
    text: String,
    points: Vec<String>,
    image: Option<String>,
    image_alt: String,
    /// Text on the right on wide screens.
    flipped: bool,
}

#[component]
async fn detail_row(cx: &Cx, row: &DetailRow) -> Result<impl View> {
    let (text_order, side_order) = if row.flipped {
        ("lg:order-2", "lg:order-1")
    } else {
        ("", "")
    };
    Ok(view! {
        <div class="grid items-center gap-8 lg:grid-cols-2 lg:gap-16">
            <div class=(format!("min-w-0 {text_order}"))>
                <h3 class="text-2xl font-semibold tracking-tight break-words text-slate-900 sm:text-3xl">(row.title.as_str())</h3>
                <p class="mt-4 text-base leading-7 break-words text-slate-600">(row.text.as_str())</p>
                if row.image.is_some() && !row.points.is_empty() {
                    <div class="mt-6">point_list(points: &row.points)</div>
                }
            </div>
            <div class=(format!("min-w-0 {side_order}"))>
                if let Some(image) = &row.image {
                    <img src=(image.as_str()) alt=(row.image_alt.as_str()) loading="lazy" decoding="async" class="mx-auto max-h-[28rem] w-auto max-w-full rounded-2xl object-contain ring-1 ring-slate-200">
                } else if !row.points.is_empty() {
                    <div class="rounded-2xl bg-brand-50 p-6 ring-1 ring-brand-100 sm:p-8">point_list(points: &row.points)</div>
                }
            </div>
        </div>
    })
}

/// Points with a tick before each.
#[component]
async fn point_list(cx: &Cx, points: &[String]) -> Result<impl View> {
    Ok(view! {
        <ul class="space-y-4">
            for point in points {
                <li class="flex items-start gap-3">
                    <span aria-hidden="true" class="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full bg-brand-600 text-xs font-bold text-white">"✓"</span>
                    <span class="text-sm leading-6 break-words text-slate-700 sm:text-base">(point.as_str())</span>
                </li>
            }
        </ul>
    })
}

/// "How it works": numbered steps. Hidden while there are none.
#[component]
async fn steps(
    cx: &Cx,
    title: &str,
    items: &[Step],
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        if !items.is_empty() {
            <section id="how-it-works" class="scroll-mt-20 bg-slate-50 py-16 sm:py-24">
                <div class="mx-auto max-w-6xl px-4 sm:px-6">
                    section_heading(eyebrow: texts.how_it_works, title: title)
                    <ol class="mt-10 flex flex-wrap justify-center gap-6">
                        for (index, item) in items.iter().enumerate() {
                            <li class="w-full min-w-0 rounded-2xl bg-white p-6 ring-1 ring-slate-200 sm:w-72 lg:w-64">
                                <span class="flex size-9 items-center justify-center rounded-full bg-brand-600 text-sm font-semibold text-white" aria-hidden="true">((index + 1).to_string())</span>
                                <h3 class="mt-4 font-semibold break-words">(item.title.get(locale, locales))</h3>
                                <p class="mt-2 text-sm leading-6 break-words text-slate-600">(item.text.get(locale, locales))</p>
                            </li>
                        }
                    </ol>
                </div>
            </section>
        }
    })
}

/// Pictures of the app: a row that scrolls sideways on phones (CSS only),
/// one centred row on wide screens. Each frame has a fixed shape, so the page doesn't
/// jump while they load. Hidden while there are none.
#[component]
async fn screenshots(
    cx: &Cx,
    title: &str,
    items: &[Screenshot],
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let shown: Vec<(&str, String)> = items
        .iter()
        .filter(|item| is_image_url(&item.image_url))
        .map(|item| {
            (
                item.image_url.as_str(),
                item.alt.get(locale, locales).to_owned(),
            )
        })
        .collect();
    Ok(view! {
        if !shown.is_empty() {
            <section id="screenshots" class="scroll-mt-20 py-16 sm:py-24">
                <div class="mx-auto max-w-6xl px-4 sm:px-6">
                    section_heading(eyebrow: texts.screenshots, title: title)
                </div>
                <ul class="mx-auto mt-10 flex max-w-6xl snap-x snap-mandatory gap-4 overflow-x-auto px-4 pb-4 sm:px-6 lg:justify-center lg:overflow-visible">
                    for (url, alt) in &shown {
                        <li class="w-56 shrink-0 snap-center sm:w-60 lg:w-44">
                            <img src=(*url) alt=(alt.as_str()) loading="lazy" decoding="async" class="aspect-[9/19] w-full rounded-2xl bg-slate-100 object-contain ring-1 ring-slate-200">
                        </li>
                    }
                </ul>
            </section>
        }
    })
}

/// Store buttons. URLs come from the admin's App status page, so they are
/// set in one place, and the buttons lead there through `/go/{store}`,
/// which counts the click; a platform without a URL shows "Coming soon".
#[component]
async fn download(
    cx: &Cx,
    title: &str,
    text: &str,
    policies: &[ReleasePolicy],
    texts: &SiteTexts,
) -> Result<impl View> {
    let store_url = |platform: Platform| {
        policies
            .iter()
            .find(|policy| policy.platform == platform)
            .filter(|policy| !policy.store_url.is_empty())
            .map(|_| href!(go::store::go, store: platform.to_string()).resolve(cx))
    };
    let stores = [
        (
            texts.store_lines[0],
            "Google Play",
            store_url(Platform::Android),
        ),
        (texts.store_lines[1], "App Store", store_url(Platform::Ios)),
    ];

    Ok(view! {
        <section id="download" class="theme-fixed scroll-mt-20 bg-slate-900 py-16 text-white sm:py-24">
            <div class="mx-auto max-w-6xl px-4 text-center sm:px-6">
                <h2 class="text-3xl font-semibold tracking-tight sm:text-4xl">(title)</h2>
                <p class="mx-auto mt-4 max-w-xl text-slate-300">(text)</p>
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
                                <span class="text-xs text-slate-400">(texts.coming_soon)</span>
                            </div>
                        }
                    }
                </div>
            </div>
        </section>
    })
}
/// The end of the page: a heading, a line, the main button and a way to ask
/// first: the contact form, or the questions while the form is off. Kept in
/// its light colours in dark mode (`theme-fixed`), like the store band.
#[component]
async fn call_to_action(
    cx: &Cx,
    content: &LandingContent,
    locale: &Locale,
    contact_form: bool,
    texts: &SiteTexts,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let text = |field: &Localized| field.get(locale, locales).to_owned();
    let (title, line, button) = (
        text(&content.cta_title),
        text(&content.cta_text),
        text(&content.button_label),
    );
    let button_link = Some(content.button_link.as_str())
        .filter(|link| is_button_link(link))
        .unwrap_or(DOWNLOAD);
    let (ask_link, ask_label) = if contact_form {
        (contact_path(cx, locale), texts.contact_us)
    } else {
        (faq_path(cx, locale), texts.questions)
    };
    Ok(view! {
        <section id="get-started" class="scroll-mt-20 py-16 sm:py-24">
            <div class="mx-auto max-w-5xl px-4 sm:px-6">
                <div class="theme-fixed rounded-3xl bg-gradient-to-br from-brand-600 to-brand-800 px-6 py-12 text-center shadow-xl sm:px-12 sm:py-16">
                    <h2 class="text-3xl font-semibold tracking-tight break-words text-white sm:text-4xl">(title.as_str())</h2>
                    <p class="mx-auto mt-4 max-w-xl text-base leading-7 break-words text-brand-100">(line.as_str())</p>
                    <div class="mt-8 flex flex-col justify-center gap-3 sm:flex-row">
                        <a href=(button_link) class="rounded-xl bg-white px-6 py-3 text-sm font-semibold text-brand-700 shadow-sm hover:bg-brand-50">(button.as_str())</a>
                        <a href=(ask_link.as_str()) class="rounded-xl px-6 py-3 text-sm font-semibold text-white ring-1 ring-white/40 hover:bg-white/10">(ask_label)</a>
                    </div>
                </div>
            </div>
        </section>
    })
}

/// The first [`LANDING_FAQS`] active FAQs, and a link to `/faq` when there
/// are more. Hidden while there are none.
#[component]
async fn faq_section(
    cx: &Cx,
    faqs: &[Faq],
    locale: &Locale,
    texts: &SiteTexts,
) -> Result<impl View> {
    let more = faqs.len() > LANDING_FAQS;
    let items = shown_faqs(cx, &faqs[..faqs.len().min(LANDING_FAQS)], locale);
    let all = faq_path(cx, locale);
    Ok(view! {
        if !items.is_empty() {
            <section id="faq" class="scroll-mt-20 py-16 sm:py-24">
                <div class="mx-auto max-w-3xl px-4 sm:px-6">
                    section_heading(eyebrow: texts.faq, title: texts.questions)
                    <div class="mt-10">faq_list(items: items)</div>
                    if more {
                        <p class="mt-6 text-center">
                            <a href=(all.as_str()) class="text-sm font-semibold text-brand-700 hover:underline">(texts.all_questions) <span aria-hidden="true">" →"</span></a>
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
