//! `GET /notices?status=live`: every notice, newest first, by status, with
//! infinite scroll (`notices/rows.rs`).
//!
//! - `notices/new.rs`: create one.
//! - `notices/notice_id.rs`: edit, end now or delete one.
//! - `POST /notices/preview`: the form, as the app will show it.

pub mod new;
pub mod notice_id;
pub mod rows;

use app_core::{
    error::{AppError, FieldErrors},
    locale::Localized,
    pagination::PageRequest,
};
use app_domain::notices::{
    Notice, NoticeFilter, NoticeInput, NoticeStatus, Severity,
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
        Column, FormNotice, ScheduleValues, Tone, alert, checkbox_field, data_table, first_error,
        form_status, localized_field, notice_card, page_header, pill_tabs, schedule_dates,
        schedule_fields, status_tabs_for, submit_button, text_field,
    },
};

crate::auth::permission_layer!(VIEW);

/// This section in the sidebar ([`crate::modules`]).
pub const MODULE: crate::modules::WebModule = crate::modules::WebModule {
    key: "notices",
    nav: &[crate::modules::NavEntry {
        label: "Notices",
        section: crate::modules::NavSection::Content,
        permission: Some(VIEW),
        href: |cx| topcoat::router::href!(index).resolve(cx),
        exact: false,
    }],
};

/// On phones the dates and platforms move under the title.
pub(crate) const HEADERS: [Column; 4] = [
    Column::main("Notice"),
    Column::secondary("Status"),
    Column::secondary("Shows"),
    Column::secondary("Platforms"),
];
const PAGE_SIZE: u32 = 25;

pub const BUTTON: &str = "rounded-lg bg-brand-600 px-4 py-3 text-sm font-semibold text-white shadow-sm hover:bg-brand-700 sm:py-2";
const SECONDARY: &str = "rounded-lg bg-white px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2";

/// Query string shared by the page and its rows fragment.
#[query_params(error = bad_request)]
#[derive(Serialize)]
pub struct NoticesQuery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

impl NoticesQuery {
    fn filter(&self) -> Result<NoticeFilter> {
        let status = self
            .status
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::parse::<NoticeStatus>)
            .transpose()
            .or_http()?;
        Ok(NoticeFilter { status })
    }

    fn page(&self) -> Result<PageRequest> {
        PageRequest::from_query(Some(PAGE_SIZE), self.cursor.as_deref()).or_http()
    }
}

/// The badge tone of a severity.
#[must_use]
pub fn severity_tone(severity: Severity) -> Tone {
    match severity {
        Severity::Info => Tone::Info,
        Severity::Warning => Tone::Warning,
        Severity::Critical => Tone::Danger,
    }
}

/// "2026-02-01 09:30 UTC → no end".
#[must_use]
pub fn shows(notice: &Notice) -> String {
    schedule_dates(notice.starts_at, notice.ends_at)
}

#[page]
pub async fn index(cx: &Cx) -> Result<impl View> {
    let query = query_params::<NoticesQuery>(cx)?;
    let selected = query.filter()?.status;
    let tabs = status_tabs_for(selected, |status| {
        href!(index)
            .query(NoticesQuery {
                status: status.map(|s| s.as_str().to_owned()),
                cursor: None,
            })
            .resolve(cx)
    });
    let can_manage = can(cx, MANAGE);

    Ok(view! {
        page_header(title: "Notices", subtitle: Some("Announcements on the app's home screen. Critical ones come first and can't be closed."),
            if can_manage {
                <a href=(href!(new::page)) class=(BUTTON)>"New notice"</a>
            }
        )
        <div class="mb-4">pill_tabs(label: "Status", tabs: &tabs)</div>
        data_table(columns: &HEADERS, body_id: "notice-rows",
            rows::notice_rows(query: query)
        )
    })
}

/// The form values, kept as typed so a failed submit shows them again.
#[derive(Debug, Clone)]
pub struct NoticeValues {
    pub title: Localized,
    pub body: Localized,
    pub image_url: String,
    pub severity: Severity,
    /// Start, end, platforms and Shown.
    pub schedule: ScheduleValues,
    /// The revision the admin started from (edit only).
    pub revision: u32,
}

impl Default for NoticeValues {
    fn default() -> Self {
        Self {
            title: Localized::new(),
            body: Localized::new(),
            image_url: String::new(),
            severity: Severity::Info,
            schedule: ScheduleValues::default(),
            revision: 0,
        }
    }
}

impl NoticeValues {
    /// Reads the urlencoded pairs; translated fields come as `title[en]`,
    /// platforms as repeated `platforms` values.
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
            body: Localized::from_form("body", pairs).unwrap_or_default(),
            image_url: value("image_url"),
            severity: value("severity").parse().unwrap_or(Severity::Info),
            schedule: ScheduleValues::from_pairs(pairs),
            revision: value("revision").parse().unwrap_or_default(),
        }
    }

    /// The domain input; unreadable dates are field errors, all at once.
    pub fn to_input(&self) -> std::result::Result<NoticeInput, AppError> {
        let (starts_at, ends_at) = self.schedule.dates()?;
        Ok(NoticeInput {
            title: self.title.clone(),
            body: self.body.clone(),
            image_url: self.image_url.clone(),
            severity: self.severity,
            platforms: self.schedule.platforms.clone(),
            starts_at,
            ends_at,
            active: self.schedule.active,
        })
    }
}

impl From<&Notice> for NoticeValues {
    fn from(notice: &Notice) -> Self {
        Self {
            title: notice.title.clone(),
            body: notice.body.clone(),
            image_url: notice.image_url.clone().unwrap_or_default(),
            severity: notice.severity,
            schedule: ScheduleValues::of(
                &notice.platforms,
                notice.starts_at,
                notice.ends_at,
                notice.active,
            ),
            revision: notice.revision,
        }
    }
}

const SEVERITY_HINTS: [(Severity, &str); 3] = [
    (Severity::Info, "News and tips. Users can close it."),
    (
        Severity::Warning,
        "Something users should know, such as slower service. Users can close it.",
    ),
    (
        Severity::Critical,
        "A problem that affects everyone. Shown first; users can't close it.",
    ),
];

const BODY_HINT: &str =
    "Short Markdown: **bold**, *italic*, [links](https://…). Link to a page for more.";

#[component]
pub async fn notice_form(
    cx: &Cx,
    action: &str,
    values: &NoticeValues,
    errors: &FieldErrors,
    notice: FormNotice,
    submit_label: &str,
    #[default] read_only: bool,
) -> Result<impl View> {
    let locales = &state(cx).site.locales;
    let preview_url = href!(preview).resolve(cx);

    Ok(view! {
        <form method="post" action=(action) hx-post=(action) hx-swap="outerHTML" class="space-y-6">
            <input type="hidden" name="revision" value=(values.revision.to_string())>
            form_status(notice: &notice, errors: errors)
            <fieldset disabled=(read_only) class="space-y-6">
                <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <fieldset>
                        <legend class="mb-2 text-sm font-medium text-slate-700">"Severity"</legend>
                        <div class="grid gap-2 sm:grid-cols-3">
                            for (severity, hint) in SEVERITY_HINTS {
                                <label class="flex cursor-pointer gap-3 rounded-lg p-3 ring-1 ring-slate-200 has-[:checked]:ring-2 has-[:checked]:ring-brand-600">
                                    <input type="radio" name="severity" value=(severity.as_str()) checked=(values.severity == severity) class="mt-0.5 size-5 border-slate-300 text-brand-600 sm:size-4">
                                    <span>
                                        <span class="block text-sm font-medium">(severity.label())</span>
                                        <span class="block text-xs text-slate-500">(hint)</span>
                                    </span>
                                </label>
                            }
                        </div>
                    </fieldset>
                    localized_field(label: "Title", name: "title", locales: locales, value: &values.title, errors: errors, required: true)
                    localized_field(label: "Text", name: "body", locales: locales, value: &values.body, errors: errors, multiline: true, required: true, rows: Some(4), hint: Some(BODY_HINT))
                    text_field(label: "Image (optional)", name: "image_url", value: values.image_url.as_str(), input_type: "url", error: first_error(errors, "image_url"), hint: Some("An https:// address of a JPEG, PNG or WebP, about 1200 × 600. Picking an upload comes with the media library."))
                    <div class="flex flex-wrap items-center gap-3">
                        <button
                            type="button"
                            hx-post=(preview_url.as_str())
                            hx-include="closest form"
                            hx-target="#notice-preview"
                            hx-swap="innerHTML"
                            class=(SECONDARY)
                        >"Preview"</button>
                        <p class="text-xs text-slate-500">"Shows each language as the app will."</p>
                    </div>
                    <div id="notice-preview" aria-live="polite"></div>
                </div>
                schedule_fields(values: &values.schedule, errors: errors)
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6">
                    <div>
                        checkbox_field(label: "Shown", name: "active", checked: values.schedule.active)
                        <p class="text-xs text-slate-500">"Untick to hide it at once, whatever the dates."</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-3">
                        <a href=(href!(index)) class="px-3 py-3 text-sm font-medium text-slate-600 hover:text-slate-900 sm:py-2">"Back to notices"</a>
                        submit_button(label: submit_label, disabled: read_only)
                    </div>
                </div>
            </fieldset>
        </form>
    })
}

/// `POST /notices/preview`: each language of the form, as the app shows it.
#[route(POST "./preview")]
pub async fn preview(cx: &Cx, Form(pairs): Form<Vec<(String, String)>>) -> Result<Response> {
    let values = NoticeValues::from_pairs(&pairs);
    let image = values.image_url.trim();
    let image = image.starts_with("https://").then_some(image.to_owned());
    let cards: Vec<(String, String, String, String, Option<String>)> = state(cx)
        .site
        .locales
        .all()
        .iter()
        .filter_map(|locale| {
            let title = values.title.exact(locale.as_str())?;
            let body = values.body.exact(locale.as_str()).unwrap_or_default();
            Some((
                locale.to_string(),
                locale.native_name().to_owned(),
                title.to_owned(),
                body.to_owned(),
                app_domain::shared::check_markdown(body).err(),
            ))
        })
        .collect();
    let severity = values.severity;

    Box::pin(fragment(
        cx,
        view! {
            if cards.is_empty() {
                <p class="text-sm text-slate-500">"Write a title to preview it."</p>
            }
            <div class="grid gap-6 sm:grid-cols-2">
                for (code, language, title, body, problem) in &cards {
                    <section>
                        <p class="mb-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">(language.as_str())</p>
                        if let Some(problem) = problem {
                            <div class="mb-2">alert(message: problem.as_str(), tone: Tone::Warning)</div>
                        }
                        notice_card(severity: severity, title: title.as_str(), body: body.as_str(), image_url: image.as_deref(), lang: code.as_str())
                    </section>
                }
            </div>
        },
    ))
    .await
}
