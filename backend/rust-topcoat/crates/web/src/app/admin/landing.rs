//! `GET /landing`: the content of the public landing page, in one form.
//!
//! - `POST /landing/save`: checks and saves; it shows on the next visit. A
//!   save over someone else's is refused and the text stays in the form.
//! - `POST /landing/preview`: the form as the real page, per language,
//!   without saving.
//! - `POST /landing/move`: the form again with one feature, number, detail
//!   row, step or screenshot moved up or down; nothing is saved.
//!
//! The form opens with the text the website shows now, built-in texts
//! included. Emptying a field brings its built-in text back.

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
};
use app_domain::landing::{
    DETAIL_POINTS, Detail, Feature, Landing, LandingContent, LandingSection, MAX_DETAILS,
    MAX_FEATURES, MAX_SCREENSHOTS, MAX_STATS, MAX_STEPS, Screenshot, Stat, Step,
    permissions::{MANAGE, VIEW},
};
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, response::Response, route},
    view::{Unescaped, View, component, view},
};

use crate::{
    app::_site,
    auth::{can, signed_in},
    http::{ResultExt, fragment, html, to_http},
    state::state,
    ui::{
        FormNotice, checkbox_field, first_error, form_outcome, form_status, landing_page,
        localized_field, page_header, submit_button, text_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "landing",
    nav: &[crate::modules::NavEntry {
        label: "Landing page",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

const CARD: &str = "grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";
const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";
const MOVE_BUTTON: &str = "rounded-lg px-3 py-3 text-xs font-medium text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50 disabled:opacity-40 sm:py-1.5";

/// What the form holds, kept as typed so a failed submit shows it again.
#[derive(Debug, Clone)]
struct Values {
    /// Always the most features, screenshots, steps, numbers and detail rows
    /// (each row with [`DETAIL_POINTS`] points); unused ones are empty.
    content: LandingContent,
    /// The save the admin started from.
    revision: u32,
}

impl Values {
    fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        let text = |name: &str| Localized::from_form(name, pairs).unwrap_or_default();
        // Each switch sends `0`, then `true` when ticked: the last one counts,
        // and a switch missing from the form counts as shown.
        let hidden = |name: &str| {
            pairs
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .is_some_and(|(_, value)| value == "0")
        };
        let content = LandingContent {
            announcement: text("announcement"),
            announcement_link: value("announcement_link"),
            hero_label: text("hero_label"),
            hero_title: text("hero_title"),
            hero_subtitle: text("hero_subtitle"),
            hero_note: text("hero_note"),
            hero_image_url: value("hero_image_url"),
            hero_image_alt: text("hero_image_alt"),
            button_label: text("button_label"),
            button_link: value("button_link"),
            features_title: text("features_title"),
            features: (0..MAX_FEATURES)
                .map(|slot| Feature {
                    icon: value(&format!("feature_{slot}_icon")),
                    title: text(&format!("feature_{slot}_title")),
                    text: text(&format!("feature_{slot}_text")),
                })
                .collect(),
            screenshots_title: text("screenshots_title"),
            screenshots: (0..MAX_SCREENSHOTS)
                .map(|slot| Screenshot {
                    image_url: value(&format!("screenshot_{slot}_image_url")),
                    alt: text(&format!("screenshot_{slot}_alt")),
                })
                .collect(),
            steps_title: text("steps_title"),
            steps: (0..MAX_STEPS)
                .map(|slot| Step {
                    title: text(&format!("step_{slot}_title")),
                    text: text(&format!("step_{slot}_text")),
                })
                .collect(),
            stats: (0..MAX_STATS)
                .map(|slot| Stat {
                    value: text(&format!("stat_{slot}_value")),
                    label: text(&format!("stat_{slot}_label")),
                })
                .collect(),
            details_title: text("details_title"),
            details: (0..MAX_DETAILS)
                .map(|slot| Detail {
                    title: text(&format!("detail_{slot}_title")),
                    text: text(&format!("detail_{slot}_text")),
                    points: (0..DETAIL_POINTS)
                        .map(|point| text(&format!("detail_{slot}_point_{point}")))
                        .collect(),
                    image_url: value(&format!("detail_{slot}_image_url")),
                    image_alt: text(&format!("detail_{slot}_image_alt")),
                })
                .collect(),
            cta_title: text("cta_title"),
            cta_text: text("cta_text"),
            hidden_sections: LandingSection::ALL
                .into_iter()
                .filter(|section| hidden(section.switch_name()))
                .collect(),
            closing_title: text("closing_title"),
            closing_text: text("closing_text"),
            seo_title: text("seo_title"),
            seo_description: text("seo_description"),
            share_image_url: value("share_image_url"),
            share_image_alt: text("share_image_alt"),
        };
        Self {
            content,
            revision: value("revision").parse().unwrap_or_default(),
        }
    }

    /// Follows `feature-1-up`, `screenshot-0-down` or `step-3-up`; anything
    /// else changes nothing.
    fn move_item(&mut self, step: &str) {
        let mut parts = step.splitn(3, '-');
        let (Some(list), Some(slot), Some(direction)) = (parts.next(), parts.next(), parts.next())
        else {
            return;
        };
        let Ok(slot) = slot.parse::<usize>() else {
            return;
        };
        let other = match direction {
            "up" => slot.checked_sub(1),
            "down" => slot.checked_add(1),
            _ => None,
        };
        let content = &mut self.content;
        match list {
            "feature" => swap(&mut content.features, slot, other),
            "screenshot" => swap(&mut content.screenshots, slot, other),
            "step" => swap(&mut content.steps, slot, other),
            "stat" => swap(&mut content.stats, slot, other),
            "detail" => swap(&mut content.details, slot, other),
            _ => {}
        }
    }
}

/// Swaps `slot` with `other` when both are in `items`.
fn swap<T>(items: &mut [T], slot: usize, other: Option<usize>) {
    if let Some(other) = other.filter(|other| slot < items.len() && *other < items.len()) {
        items.swap(slot, other);
    }
}

impl From<Landing> for Values {
    fn from(landing: Landing) -> Self {
        let mut content = landing.content;
        content.features.resize_with(MAX_FEATURES, Feature::default);
        content
            .screenshots
            .resize_with(MAX_SCREENSHOTS, Screenshot::default);
        content.steps.resize_with(MAX_STEPS, Step::default);
        content.stats.resize_with(MAX_STATS, Stat::default);
        content.details.resize_with(MAX_DETAILS, Detail::default);
        for detail in &mut content.details {
            detail.points.resize_with(DETAIL_POINTS, Localized::new);
        }
        Self {
            content,
            revision: landing.revision,
        }
    }
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let landing = state(cx).landing.current().await.or_http()?;
    let values = Values::from(landing);
    let errors = FieldErrors::new();
    let read_only = !can(cx, MANAGE);

    Ok(view! {
        page_header(title: "Landing page", subtitle: Some("The public page at /. A save shows on the next visit. Empty a field to get its built-in text back."),
            <a href=(href!(_site::home)) target="_blank" rel="noopener" hx-boost="false" class=(SECONDARY)>"Open the website"</a>
        )
        landing_form(values: &values, errors: &errors, notice: FormNotice::None, read_only: read_only)
    })
}

#[route(POST "./save")]
pub async fn save(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    if !can(cx, MANAGE) {
        return Err(to_http(AppError::Forbidden));
    }
    let mut values = Values::from_pairs(&pairs);
    let actor = signed_in(cx).actor();
    let result = state(cx)
        .landing
        .save(&actor, values.revision, values.content.clone())
        .await;
    let (errors, notice) = match result {
        Ok(saved) => {
            values = Values::from(saved);
            (FieldErrors::new(), FormNotice::Saved)
        }
        Err(error) => form_outcome(error)?,
    };
    Box::pin(fragment(
        cx,
        view! { landing_form(values: &values, errors: &errors, notice: notice) },
    ))
    .await
}

#[route(POST "./move")]
pub async fn move_item(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let mut values = Values::from_pairs(&pairs);
    if let Some((_, step)) = pairs.iter().find(|(key, _)| key == "move") {
        values.move_item(step);
    }
    let errors = FieldErrors::new();
    Box::pin(fragment(
        cx,
        view! { landing_form(values: &values, errors: &errors, notice: FormNotice::None, moved: true) },
    ))
    .await
}

/// A frame showing `page`, where nothing can run or open.
///
/// `<` is escaped too, which `view!` doesn't do in attributes: htmx removes
/// the first `<head>…</head>` it finds in a response, wherever it is, and the
/// page would lose its styles.
fn preview_frame(language: &str, page: &str) -> String {
    let escape = |text: &str| {
        text.replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
    };
    format!(
        "<iframe title=\"Preview ({})\" sandbox=\"\" srcdoc=\"{}\" class=\"h-[36rem] w-full rounded-xl border border-slate-200 bg-white\"></iframe>",
        escape(language),
        escape(page)
    )
}

/// Each language as the real page, in a frame where nothing can run or open.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let app = state(cx);
    let mut content = Values::from_pairs(&pairs).content;
    content.features.retain(|feature| !feature.is_empty());
    content
        .screenshots
        .retain(|screenshot| !screenshot.is_empty());
    content.steps.retain(|step| !step.is_empty());
    content.stats.retain(|stat| !stat.is_empty());
    content.details.retain(|detail| !detail.is_empty());
    for detail in &mut content.details {
        detail.points.retain(|point| !point.is_empty());
    }
    let mut data = app.landing_cache.load().await.or_http()?;
    data.content = app.landing.filled(content);
    let mut pages = Vec::new();
    for locale in app.site.locales.all() {
        let (data, language) = (data.clone(), locale.clone());
        let page = view! { landing_page(data: data, locale: language, preview: true) };
        pages.push((locale, Box::pin(html(cx, page)).await?));
    }
    Box::pin(fragment(
        cx,
        view! {
            <div class="grid gap-6 lg:grid-cols-2">
                for (locale, page) in &pages {
                    <section>
                        <p class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">(locale.native_name())</p>
                        (Unescaped::new_unchecked(preview_frame(locale.native_name(), page)))
                    </section>
                }
            </div>
        },
    ))
    .await
}

const LINK_HINT: &str =
    "https://…, a page of this site such as /contact, or a part of this page such as #features.";
const IMAGE_HINT: &str = "An image from the media library, or an https:// address. Empty: a phone drawn by the page. Upright or square pictures fit best.";

#[component]
async fn landing_form(
    cx: &Cx,
    values: &Values,
    errors: &FieldErrors,
    notice: FormNotice,
    #[default] read_only: bool,
    /// Something was just moved, which is not saved yet.
    #[default]
    moved: bool,
) -> Result<impl View> {
    let action = href!(save).resolve(cx);
    let preview_url = href!(preview).resolve(cx);
    Ok(view! {
        <form method="post" action=(action.as_str()) hx-post=(action.as_str()) hx-swap="outerHTML show:window:top" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="min-w-0 space-y-6">
                top_fields(content: &values.content, errors: errors)
                stats_fields(content: &values.content, errors: errors)
                features_fields(content: &values.content, errors: errors, moved: moved)
                details_fields(content: &values.content, errors: errors)
                steps_fields(content: &values.content, errors: errors)
                screenshots_fields(content: &values.content, errors: errors)
                closing_fields(content: &values.content, errors: errors)
                cta_fields(content: &values.content, errors: errors)
                search_fields(content: &values.content, errors: errors)
                <div class=(CARD)>
                    <div class="flex flex-wrap items-center justify-between gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#landing-preview"
                            hx-swap="innerHTML"
                            class=(SECONDARY)
                        >"Preview"</button>
                        submit_button(label: "Save and publish", disabled: read_only)
                    </div>
                    <p class="text-xs text-slate-500">"The preview is the page as it will look, in each language. The website shows the default language."</p>
                    <div id="landing-preview" aria-live="polite"></div>
                </div>
            </fieldset>
        </form>
    })
}

/// Announcement, hero and main button.
#[component]
async fn top_fields(cx: &Cx, content: &LandingContent, errors: &FieldErrors) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let button_hint = format!("Empty: the store buttons further down. {LINK_HINT}");
    Ok(view! {
        <section class=(CARD)>
            <h2 class="font-semibold">"Announcement"</h2>
            localized_field(label: "Text", name: "announcement", locales: locales, value: &content.announcement, errors: errors, hint: Some("A bar above the menu. Empty: no bar. 120 characters."))
            text_field(label: "Link", name: "announcement_link", value: content.announcement_link.as_str(), error: first_error(errors, "announcement_link"), hint: Some(LINK_HINT))
        </section>
        <section class=(CARD)>
            <h2 class="font-semibold">"Top of the page"</h2>
            localized_field(label: "Small line", name: "hero_label", locales: locales, value: &content.hero_label, errors: errors, hint: Some("Above the title. 60 characters."))
            localized_field(label: "Title", name: "hero_title", locales: locales, value: &content.hero_title, errors: errors, hint: Some("80 characters; short ones look best."))
            localized_field(label: "Subtitle", name: "hero_subtitle", locales: locales, value: &content.hero_subtitle, errors: errors, multiline: true, rows: Some(3), hint: Some("250 characters."))
            localized_field(label: "Line under the buttons", name: "hero_note", locales: locales, value: &content.hero_note, errors: errors, hint: Some("Where the app runs, such as the lowest Android and iOS versions. 120 characters."))
            text_field(label: "Picture", name: "hero_image_url", value: content.hero_image_url.as_str(), error: first_error(errors, "hero_image_url"), hint: Some(IMAGE_HINT), image_picker: true)
            localized_field(label: "What the picture shows", name: "hero_image_alt", locales: locales, value: &content.hero_image_alt, errors: errors, hint: Some("For people who can't see it. Needed with a picture."))
        </section>
        <section class=(CARD)>
            <h2 class="font-semibold">"Main button"</h2>
            localized_field(label: "Text", name: "button_label", locales: locales, value: &content.button_label, errors: errors, hint: Some("30 characters."))
            text_field(label: "Address", name: "button_link", value: content.button_link.as_str(), error: first_error(errors, "button_link"), hint: Some(button_hint.as_str()))
        </section>
    })
}

#[component]
async fn features_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
    moved: bool,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Features"</h2>
                <p class="text-xs text-slate-500">(format!("Up to {MAX_FEATURES}, in this order. Empty cards are left out."))</p>
                if moved {
                    <p class="mt-2 text-sm font-medium text-amber-700" role="status">"Save to keep the new order."</p>
                }
            </div>
            localized_field(label: "Heading", name: "features_title", locales: locales, value: &content.features_title, errors: errors, hint: Some("80 characters."))
            <div class="grid gap-4 lg:grid-cols-2">
                #[key(slot)]
                for (slot, feature) in content.features.iter().enumerate() {
                    feature_fields(slot: slot, feature: feature, errors: errors)
                }
            </div>
        </section>
    })
}

#[component]
async fn feature_fields(
    cx: &Cx,
    slot: usize,
    feature: &Feature,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let icon = format!("feature_{slot}_icon");
    let title = format!("feature_{slot}_title");
    let text = format!("feature_{slot}_text");
    Ok(view! {
        <div class="grid min-w-0 content-start gap-4 rounded-lg border border-slate-200 p-4">
            item_header(list: "feature", label: "Feature", slot: slot, count: MAX_FEATURES)
            text_field(label: "Icon", name: icon.as_str(), value: feature.icon.as_str(), error: first_error(errors, &icon), hint: Some("One emoji."))
            localized_field(label: "Title", name: title.as_str(), locales: locales, value: &feature.title, errors: errors)
            localized_field(label: "Text", name: text.as_str(), locales: locales, value: &feature.text, errors: errors, multiline: true, rows: Some(2))
        </div>
    })
}

/// The title of one card in a list, with its Up and Down buttons.
#[component]
async fn item_header(
    cx: &Cx,
    list: &str,
    label: &str,
    slot: usize,
    count: usize,
) -> Result<impl View> {
    let move_url = href!(move_item).resolve(cx);
    let number = slot + 1;
    let moves = [("Up", "up", slot == 0), ("Down", "down", number == count)];
    let lower = label.to_lowercase();
    Ok(view! {
        <div class="flex items-center justify-between gap-3">
            <h3 class="text-sm font-semibold">(format!("{label} {number}"))</h3>
            <div class="flex gap-2">
                for (text, direction, at_end) in moves {
                    <button
                        type="button"
                        hx-post=(move_url.as_str())
                        hx-include="closest form"
                        hx-vals=(format!("{{\"move\": \"{list}-{slot}-{direction}\"}}"))
                        hx-target="closest form"
                        hx-swap="outerHTML"
                        disabled=(at_end)
                        aria-label=(format!("Move {lower} {number} {direction}"))
                        class=(MOVE_BUTTON)
                    >(text)</button>
                }
            </div>
        </div>
    })
}

/// "Show on the page": a hidden `0` and a checkbox, so an unticked box still
/// sends a value (see [`Values::from_pairs`]).
#[component]
async fn show_switch(
    cx: &Cx,
    content: &LandingContent,
    section: LandingSection,
) -> Result<impl View> {
    let (name, shown) = (section.switch_name(), content.shows(section));
    Ok(view! {
        <input type="hidden" name=(name) value="0">
        checkbox_field(label: "Show on the page", name: name, checked: shown)
    })
}

/// The numbers band under the top of the page.
#[component]
async fn stats_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Numbers"</h2>
                <p class="text-xs text-slate-500">(format!("Up to {MAX_STATS} short facts under the top of the page, such as \"4\" and \"platforms\". Only write numbers that are true. Emptying them all brings the built-in ones back."))</p>
            </div>
            show_switch(content: content, section: LandingSection::Stats)
            <div class="grid gap-4 lg:grid-cols-2">
                #[key(slot)]
                for (slot, stat) in content.stats.iter().enumerate() {
                    stat_fields(slot: slot, stat: stat, errors: errors)
                }
            </div>
        </section>
    })
}

#[component]
async fn stat_fields(cx: &Cx, slot: usize, stat: &Stat, errors: &FieldErrors) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let value = format!("stat_{slot}_value");
    let label = format!("stat_{slot}_label");
    Ok(view! {
        <div class="grid min-w-0 content-start gap-4 rounded-lg border border-slate-200 p-4">
            item_header(list: "stat", label: "Number", slot: slot, count: MAX_STATS)
            localized_field(label: "Value", name: value.as_str(), locales: locales, value: &stat.value, errors: errors, hint: Some("Short: 4, 10k, 24/7. 12 characters."))
            localized_field(label: "What it counts", name: label.as_str(), locales: locales, value: &stat.label, errors: errors, hint: Some("60 characters."))
        </div>
    })
}

/// "Why people choose it": rows with a paragraph, points and a picture.
#[component]
async fn details_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Detail rows"</h2>
                <p class="text-xs text-slate-500">(format!("Up to {MAX_DETAILS} rows after the features, each with a paragraph, up to {DETAIL_POINTS} points and an optional picture. Rows take turns left and right on wide screens. Emptying them all brings the built-in ones back."))</p>
            </div>
            show_switch(content: content, section: LandingSection::Details)
            localized_field(label: "Heading", name: "details_title", locales: locales, value: &content.details_title, errors: errors, hint: Some("80 characters."))
            <div class="grid gap-4">
                #[key(slot)]
                for (slot, detail) in content.details.iter().enumerate() {
                    detail_fields(slot: slot, detail: detail, errors: errors)
                }
            </div>
        </section>
    })
}

#[component]
async fn detail_fields(
    cx: &Cx,
    slot: usize,
    detail: &Detail,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let title = format!("detail_{slot}_title");
    let text = format!("detail_{slot}_text");
    let image = format!("detail_{slot}_image_url");
    let alt = format!("detail_{slot}_image_alt");
    let points: Vec<(String, String, &Localized)> = detail
        .points
        .iter()
        .enumerate()
        .map(|(number, point)| {
            (
                format!("detail_{slot}_point_{number}"),
                format!("Point {}", number + 1),
                point,
            )
        })
        .collect();
    let points_error = first_error(errors, &format!("detail_{slot}_points"));
    Ok(view! {
        <div class="grid min-w-0 content-start gap-4 rounded-lg border border-slate-200 p-4">
            item_header(list: "detail", label: "Row", slot: slot, count: MAX_DETAILS)
            localized_field(label: "Title", name: title.as_str(), locales: locales, value: &detail.title, errors: errors, hint: Some("60 characters."))
            localized_field(label: "Text", name: text.as_str(), locales: locales, value: &detail.text, errors: errors, multiline: true, rows: Some(3), hint: Some("300 characters."))
            <div class="grid gap-4 lg:grid-cols-3">
                #[key(name)]
                for (name, label, point) in &points {
                    localized_field(label: label.as_str(), name: name.as_str(), locales: locales, value: *point, errors: errors, hint: Some("Optional. 80 characters."))
                }
            </div>
            if let Some(problem) = points_error {
                <p class="text-sm text-rose-600">(problem)</p>
            }
            text_field(label: "Picture", name: image.as_str(), value: detail.image_url.as_str(), error: first_error(errors, &image), hint: Some("Optional. The media library, or an https:// address. Empty: the points show in a card."), image_picker: true)
            localized_field(label: "What the picture shows", name: alt.as_str(), locales: locales, value: &detail.image_alt, errors: errors, hint: Some("For people who can't see it. Needed with a picture."))
        </div>
    })
}

/// "How it works": numbered steps.
#[component]
async fn steps_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"How it works"</h2>
                <p class="text-xs text-slate-500">(format!("Up to {MAX_STEPS} numbered steps, in this order. Emptying them all brings the built-in ones back."))</p>
            </div>
            show_switch(content: content, section: LandingSection::Steps)
            localized_field(label: "Heading", name: "steps_title", locales: locales, value: &content.steps_title, errors: errors, hint: Some("80 characters."))
            <div class="grid gap-4 lg:grid-cols-2">
                #[key(slot)]
                for (slot, step) in content.steps.iter().enumerate() {
                    step_fields(slot: slot, step: step, errors: errors)
                }
            </div>
        </section>
    })
}

#[component]
async fn step_fields(cx: &Cx, slot: usize, step: &Step, errors: &FieldErrors) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let title = format!("step_{slot}_title");
    let text = format!("step_{slot}_text");
    Ok(view! {
        <div class="grid min-w-0 content-start gap-4 rounded-lg border border-slate-200 p-4">
            item_header(list: "step", label: "Step", slot: slot, count: MAX_STEPS)
            localized_field(label: "Title", name: title.as_str(), locales: locales, value: &step.title, errors: errors, hint: Some("60 characters."))
            localized_field(label: "Text", name: text.as_str(), locales: locales, value: &step.text, errors: errors, multiline: true, rows: Some(2), hint: Some("200 characters."))
        </div>
    })
}

/// Pictures of the app. Hidden on the page while empty.
#[component]
async fn screenshots_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Screenshots"</h2>
                <p class="text-xs text-slate-500">(format!("Up to {MAX_SCREENSHOTS}, in this order. Upright phone screenshots fit best; phones scroll through them sideways. The section shows once a screenshot is added."))</p>
            </div>
            localized_field(label: "Heading", name: "screenshots_title", locales: locales, value: &content.screenshots_title, errors: errors, hint: Some("80 characters."))
            <div class="grid gap-4 lg:grid-cols-2">
                #[key(slot)]
                for (slot, screenshot) in content.screenshots.iter().enumerate() {
                    screenshot_fields(slot: slot, screenshot: screenshot, errors: errors)
                }
            </div>
        </section>
    })
}

#[component]
async fn screenshot_fields(
    cx: &Cx,
    slot: usize,
    screenshot: &Screenshot,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let image = format!("screenshot_{slot}_image_url");
    let alt = format!("screenshot_{slot}_alt");
    Ok(view! {
        <div class="grid min-w-0 content-start gap-4 rounded-lg border border-slate-200 p-4">
            item_header(list: "screenshot", label: "Screenshot", slot: slot, count: MAX_SCREENSHOTS)
            text_field(label: "Picture", name: image.as_str(), value: screenshot.image_url.as_str(), error: first_error(errors, &image), hint: Some("The media library, or an https:// address."), image_picker: true)
            localized_field(label: "What it shows", name: alt.as_str(), locales: locales, value: &screenshot.alt, errors: errors, hint: Some("For people who can't see it. Needed with a picture."))
        </div>
    })
}

#[component]
async fn closing_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Store buttons"</h2>
                <p class="text-xs text-slate-500">"The store addresses come from App status, the questions below them from FAQs."</p>
            </div>
            localized_field(label: "Title", name: "closing_title", locales: locales, value: &content.closing_title, errors: errors, hint: Some("80 characters."))
            localized_field(label: "Text", name: "closing_text", locales: locales, value: &content.closing_text, errors: errors, multiline: true, rows: Some(2), hint: Some("300 characters."))
        </section>
    })
}

/// The call to action at the end of the page.
#[component]
async fn cta_fields(cx: &Cx, content: &LandingContent, errors: &FieldErrors) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Call to action"</h2>
                <p class="text-xs text-slate-500">"The last part of the page, after the questions: a heading, a line of text, the main button and a link to the contact form (or the questions, while the form is off)."</p>
            </div>
            show_switch(content: content, section: LandingSection::Cta)
            localized_field(label: "Heading", name: "cta_title", locales: locales, value: &content.cta_title, errors: errors, hint: Some("80 characters."))
            localized_field(label: "Text", name: "cta_text", locales: locales, value: &content.cta_text, errors: errors, multiline: true, rows: Some(2), hint: Some("200 characters."))
        </section>
    })
}

/// The title and description in search results, and the picture of link
/// previews.
#[component]
async fn search_fields(
    cx: &Cx,
    content: &LandingContent,
    errors: &FieldErrors,
) -> Result<impl View> {
    let site = &state(cx).site;
    let title_hint = format!(
        "Search results and the browser tab show \"{} · …\". 60 characters.",
        site.app_name
    );
    Ok(view! {
        <section class=(CARD)>
            <div>
                <h2 class="font-semibold">"Search and sharing"</h2>
                <p class="text-xs text-slate-500">"What search engines show, and the preview when someone shares the page."</p>
            </div>
            localized_field(label: "Title", name: "seo_title", locales: &site.locales, value: &content.seo_title, errors: errors, hint: Some(title_hint.as_str()))
            localized_field(label: "Description", name: "seo_description", locales: &site.locales, value: &content.seo_description, errors: errors, multiline: true, rows: Some(2), hint: Some("One or two sentences. 160 characters."))
            text_field(label: "Share picture", name: "share_image_url", value: content.share_image_url.as_str(), error: first_error(errors, "share_image_url"), hint: Some("1200 × 630, PNG or JPEG. Empty: the logo on a light background."), image_picker: true)
            localized_field(label: "What the share picture shows", name: "share_image_alt", locales: &site.locales, value: &content.share_image_alt, errors: errors, hint: Some("Needed with a picture."))
        </section>
    })
}
