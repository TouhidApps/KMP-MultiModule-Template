//! `GET /banners?status=live&placement=home_top`: every banner, newest
//! first, by status and placement, with infinite scroll (`banners/rows.rs`).
//!
//! - `banners/new.rs`: create one.
//! - `banners/banner_id.rs`: edit, end now or delete one.
//! - `POST /banners/preview`: the form, as the app will show it.

pub mod banner_id;
pub mod new;
pub mod rows;

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
    pagination::PageRequest,
};
use app_domain::banners::{
    Banner, BannerFilter, BannerInput, BannerLink, BannerStatus, MAX_PRIORITY, Placement,
    permissions::{MANAGE, VIEW},
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{content::Form, href, page, query_params, response::Response, route},
    view::{View, component, view},
};

use crate::{
    auth::can,
    http::{ResultExt, fragment},
    state::state,
    ui::{
        Column, FormNotice, ScheduleValues, StatusTab, Tone, alert, banner_card, banner_link_text,
        checkbox_field, data_table, first_error, form_status, localized_field, page_header,
        pill_tabs, schedule_fields, select_field, status_tabs_for, submit_button, text_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "banners",
    nav: &[crate::modules::NavEntry {
        label: "Promo banners",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the status, placement and clicks move under the title.
pub(crate) const HEADERS: [Column; 5] = [
    Column::main("Banner"),
    Column::secondary("Status"),
    Column::secondary("Placement"),
    Column::secondary("Priority"),
    Column::secondary("Clicks"),
];
const PAGE_SIZE: u32 = 25;

pub const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize, Clone)]
pub struct BannersQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl BannersQuery {
    fn filter(&self) -> Result<BannerFilter> {
        let status = self
            .status
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<BannerStatus>)
            .transpose()
            .or_http()?;
        let placement = self
            .placement
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<Placement>)
            .transpose()
            .or_http()?;
        Ok(BannerFilter { status, placement })
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// "All places" plus one tab per placement, keeping the status tab.
fn placement_tabs(cx: &Cx, query: &BannersQuery, selected: Option<Placement>) -> Vec<StatusTab> {
    std::iter::once(None)
        .chain(Placement::ALL.into_iter().map(Some))
        .map(|placement| {
            let label = placement.map_or("All places", Placement::label).to_owned();
            let url = href!(index)
                .query(BannersQuery {
                    placement: placement.map(|p| p.as_str().to_owned()),
                    cursor: None,
                    ..query.clone()
                })
                .resolve(cx);
            (label, url, placement == selected)
        })
        .collect()
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<BannersQuery>(cx)?;
    let filter = query.filter()?;
    let status_tabs = status_tabs_for(filter.status, |status| {
        href!(index)
            .query(BannersQuery {
                status: status.map(|s| s.as_str().to_owned()),
                cursor: None,
                ..query.clone()
            })
            .resolve(cx)
    });
    let place_tabs = placement_tabs(cx, query, filter.placement);
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: "Promo banners", subtitle: Some("Pictures in fixed places in the app. Higher priority shows first; the app counts taps."),
            if can_manage {
                <a href=(href!(new::page)) class=(BUTTON)>"New banner"</a>
            }
        )
        <div class="mb-4 space-y-2">
            pill_tabs(label: "Status", tabs: &status_tabs)
            pill_tabs(label: "Placement", tabs: &place_tabs)
        </div>
        data_table(columns: &HEADERS, body_id: "banner-rows",
            rows::banner_rows(query: &query)
        )
    })
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Clone)]
pub struct BannerValues {
    pub title: Localized,
    pub image_url: Localized,
    pub link: String,
    pub placement: Placement,
    /// As typed; checked on submit.
    pub priority: String,
    /// Start, end, platforms and Shown.
    pub schedule: ScheduleValues,
    /// The revision the admin started from (edit only).
    pub revision: u32,
}

impl Default for BannerValues {
    fn default() -> Self {
        Self {
            title: Localized::new(),
            image_url: Localized::new(),
            link: String::new(),
            placement: Placement::HomeTop,
            priority: "50".to_owned(),
            schedule: ScheduleValues::default(),
            revision: 0,
        }
    }
}

impl BannerValues {
    /// Reads the urlencoded pairs; translated fields come as `title[en]`.
    #[must_use]
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let value = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .unwrap_or_default()
        };
        Self {
            title: Localized::from_form("title", pairs).unwrap_or_default(),
            image_url: Localized::from_form("image_url", pairs).unwrap_or_default(),
            link: value("link"),
            placement: value("placement").parse().unwrap_or(Placement::HomeTop),
            priority: value("priority"),
            schedule: ScheduleValues::from_pairs(pairs),
            revision: value("revision").parse().unwrap_or_default(),
        }
    }

    /// The domain input. Unreadable dates are field errors; an unreadable
    /// priority becomes an out-of-range one, so the domain reports it with
    /// every other problem at once.
    pub fn to_input(&self) -> std::result::Result<BannerInput, AppError> {
        let priority = self.priority.trim().parse::<u8>().unwrap_or(u8::MAX);
        let (starts_at, ends_at) = self.schedule.dates()?;
        Ok(BannerInput {
            title: self.title.clone(),
            image_url: self.image_url.clone(),
            link: self.link.clone(),
            placement: self.placement,
            priority,
            platforms: self.schedule.platforms.clone(),
            starts_at,
            ends_at,
            active: self.schedule.active,
        })
    }
}

impl From<&Banner> for BannerValues {
    fn from(banner: &Banner) -> Self {
        Self {
            title: banner.title.clone(),
            image_url: banner.image_url.clone(),
            link: banner
                .link
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            placement: banner.placement,
            priority: banner.priority.to_string(),
            schedule: ScheduleValues::of(
                &banner.platforms,
                banner.starts_at,
                banner.ends_at,
                banner.active,
            ),
            revision: banner.revision,
        }
    }
}

const IMAGE_HINT: &str = "An image from the media library, or an https:// address of a JPEG, PNG or WebP, per language; other languages use the default one. Sizes: top 1200 × 500, between items 1200 × 630, More 1200 × 300.";
const LINK_HINT: &str = "Optional. https://… opens a page in the in-app browser; app:settings or app:plans/pro opens a screen in the app.";

#[component]
pub async fn banner_form(
    cx: &Cx,
    action: &str,
    values: &BannerValues,
    errors: &FieldErrors,
    notice: FormNotice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let preview_url = href!(preview).resolve(cx);
    let placements: Vec<(&str, &str)> = Placement::ALL
        .iter()
        .map(|placement| (placement.as_str(), placement.label()))
        .collect();
    let priority_hint = format!("0 to {MAX_PRIORITY}; higher shows first in its placement.");

    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-6">
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    localized_field(label: "Image", name: "image_url", locales: locales, value: &values.image_url, errors: errors, required: true, hint: Some(IMAGE_HINT), image_picker: true)
                    localized_field(label: "Alt text", name: "title", locales: locales, value: &values.title, errors: errors, required: true, hint: Some("What the picture says, for screen readers. Also the banner's name here."))
                    text_field(label: "Link", name: "link", value: values.link.as_str(), error: first_error(errors, "link"), hint: Some(LINK_HINT))
                    <div class="grid gap-4 sm:grid-cols-2">
                        select_field(label: "Placement", name: "placement", options: &placements, value: values.placement.as_str(), error: first_error(errors, "placement"))
                        text_field(label: "Priority", name: "priority", value: values.priority.as_str(), input_type: "number", error: first_error(errors, "priority"), hint: Some(priority_hint.as_str()))
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#banner-preview"
                            hx-swap="innerHTML"
                            class=(SECONDARY)
                        >"Preview"</button>
                        <p class="text-xs text-slate-500">"Shows each language as the app will."</p>
                    </div>
                    <div id="banner-preview" aria-live="polite"></div>
                </div>
                schedule_fields(values: &values.schedule, errors: errors)
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <div>
                        checkbox_field(label: "Shown", name: "active", checked: values.schedule.active)
                        <p class="text-xs text-slate-500">"Untick to hide it at once, whatever the dates."</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to banners"</a>
                        submit_button(label: submit_label, disabled: read_only)
                    </div>
                </div>
            </fieldset>
        </form>
    })
}

/// One language of the preview: code, name, image, alt text.
type PreviewCard = (String, String, String, String);

/// `POST /banners/preview`: each language of the form, as the app shows it.
/// A language without its own image uses the default one, as the app does.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = BannerValues::from_pairs(&pairs);
    let locales = &state(cx).site.locales;
    let default = locales.default_locale().as_str();
    let fallback_image = values.image_url.exact(default).unwrap_or_default().trim();
    let link = values.link.trim();
    let (link_text, link_problem) = if link.is_empty() {
        (banner_link_text(None), None)
    } else {
        match BannerLink::parse(link) {
            Ok(link) => (banner_link_text(Some(&link)), None),
            Err(problem) => (String::new(), Some(problem)),
        }
    };
    let cards: Vec<PreviewCard> = locales
        .all()
        .iter()
        .filter_map(|locale| {
            let title = values.title.exact(locale.as_str())?;
            let image = values
                .image_url
                .exact(locale.as_str())
                .map_or(fallback_image, str::trim);
            app_domain::shared::is_image_url(image).then(|| {
                (
                    locale.to_string(),
                    locale.native_name().to_owned(),
                    image.to_owned(),
                    title.to_owned(),
                )
            })
        })
        .collect();

    Box::pin(fragment(
        cx,
        view! {
            if let Some(problem) = &link_problem {
                <div class="mb-3">alert(message: problem.as_str(), tone: Tone::Warning)</div>
            }
            if cards.is_empty() {
                <p class="text-sm text-slate-500">"Add an image and alt text to preview it."</p>
            }
            <div class="grid gap-6 sm:grid-cols-2">
                for (code, language, image, title) in &cards {
                    <section>
                        <p class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">(language.as_str())</p>
                        banner_card(image_url: image.as_str(), title: title.as_str(), link_text: link_text.as_str(), lang: code.as_str())
                    </section>
                }
            </div>
        },
    ))
    .await
}
