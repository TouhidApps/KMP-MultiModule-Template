//! Admin pieces shared by content that shows for a while (notices,
//! banners): status tabs and badges, the date range, and the start, end and
//! platform fields with their form values.

use app_core::error::{AppError, FieldErrors};
use app_domain::{app_status::Platform, shared::ScheduleStatus};
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

use super::{Tone, date_time, first_error, text_field};
use crate::http::{datetime_local_value, parse_datetime_local};

/// The badge tone of a status.
#[must_use]
pub fn schedule_tone(status: ScheduleStatus) -> Tone {
    match status {
        ScheduleStatus::Live => Tone::Success,
        ScheduleStatus::Scheduled => Tone::Info,
        ScheduleStatus::Ended | ScheduleStatus::Hidden => Tone::Neutral,
    }
}

/// "2026-02-01 09:30 UTC → 2026-02-03 18:00 UTC", or "… → no end".
#[must_use]
pub fn schedule_dates(starts_at: DateTime<Utc>, ends_at: Option<DateTime<Utc>>) -> String {
    let start = date_time(starts_at);
    match ends_at {
        Some(end) => format!("{start} → {}", date_time(end)),
        None => format!("{start} → no end"),
    }
}

/// One status tab: label, link, and whether it is the current one.
pub type StatusTab = (String, String, bool);

/// "All" plus one tab per status; `url` builds a tab's link.
pub fn status_tabs_for(
    selected: Option<ScheduleStatus>,
    url: impl Fn(Option<ScheduleStatus>) -> String,
) -> Vec<StatusTab> {
    std::iter::once(None)
        .chain(ScheduleStatus::ALL.into_iter().map(Some))
        .map(|status| {
            let label = status.map_or("All", ScheduleStatus::label).to_owned();
            (label, url(status), status == selected)
        })
        .collect()
}

/// A row of pill links, the current one filled. `label` names the group
/// for screen readers.
#[component]
pub async fn pill_tabs(cx: &Cx, label: &str, tabs: &[StatusTab]) -> Result<impl View> {
    Ok(view! {
        <nav class="flex flex-wrap gap-2 text-sm" aria-label=(label)>
            for (name, url, current) in tabs {
                if *current {
                    <span class="rounded-full bg-brand-600 px-3 py-1.5 font-medium text-white" aria-current="page">(name.as_str())</span>
                } else {
                    <a href=(url.as_str()) class="rounded-full bg-white px-3 py-1.5 text-slate-600 ring-1 ring-slate-200 hover:bg-slate-50">(name.as_str())</a>
                }
            }
        </nav>
    })
}

/// A start and an end, each `None` when left empty.
pub type StartAndEnd = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

/// The schedule part of a form, kept as typed so a failed submit shows it
/// again.
#[derive(Debug, Clone)]
pub struct ScheduleValues {
    pub platforms: Vec<Platform>,
    /// `datetime-local` text in UTC; empty means now.
    pub starts_at: String,
    /// Empty means no end.
    pub ends_at: String,
    /// "Shown".
    pub active: bool,
}

impl Default for ScheduleValues {
    fn default() -> Self {
        Self {
            platforms: Vec::new(),
            starts_at: String::new(),
            ends_at: String::new(),
            active: true,
        }
    }
}

impl ScheduleValues {
    /// Reads `starts_at`, `ends_at`, `active` and repeated `platforms`.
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
            platforms: pairs
                .iter()
                .filter(|(key, _)| key == "platforms")
                .filter_map(|(_, value)| value.parse().ok())
                .collect(),
            starts_at: value("starts_at"),
            ends_at: value("ends_at"),
            active: value("active") == "true",
        }
    }

    /// The stored values, for the edit form.
    #[must_use]
    pub fn of(
        platforms: &[Platform],
        starts_at: DateTime<Utc>,
        ends_at: Option<DateTime<Utc>>,
        active: bool,
    ) -> Self {
        Self {
            platforms: platforms.to_vec(),
            starts_at: datetime_local_value(Some(starts_at)),
            ends_at: datetime_local_value(ends_at),
            active,
        }
    }

    /// The start and end; unreadable ones are field errors, both at once.
    pub fn dates(&self) -> std::result::Result<StartAndEnd, AppError> {
        let starts_at = parse_datetime_local(&self.starts_at, "starts_at", "now");
        let ends_at = parse_datetime_local(&self.ends_at, "ends_at", "no end");
        match (starts_at, ends_at) {
            (Ok(starts_at), Ok(ends_at)) => Ok((starts_at, ends_at)),
            (starts, ends) => {
                let mut fields = FieldErrors::new();
                for error in [starts.err(), ends.err()].into_iter().flatten() {
                    if let AppError::Validation(more) = error {
                        fields.extend(more);
                    }
                }
                Err(AppError::Validation(fields))
            }
        }
    }
}

/// Starts, Ends (UTC) and the platform checkboxes, in one card.
#[component]
pub async fn schedule_fields(
    cx: &Cx,
    values: &ScheduleValues,
    errors: &FieldErrors,
) -> Result<impl View> {
    Ok(view! {
        <div class="grid gap-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:grid-cols-2 sm:p-6">
            text_field(label: "Starts (UTC)", name: "starts_at", value: values.starts_at.as_str(), input_type: "datetime-local", error: first_error(errors, "starts_at"), hint: Some("Empty: now."))
            text_field(label: "Ends (UTC)", name: "ends_at", value: values.ends_at.as_str(), input_type: "datetime-local", error: first_error(errors, "ends_at"), hint: Some("Empty: no end; it shows until you end or hide it."))
            <fieldset class="sm:col-span-2">
                <legend class="mb-2 text-sm font-medium text-slate-700">"Platforms"</legend>
                <div class="flex flex-wrap gap-x-6 gap-y-2 text-sm">
                    for platform in Platform::ALL {
                        <label class="flex min-h-11 items-center gap-2 sm:min-h-0">
                            <input type="checkbox" name="platforms" value=(platform.as_str()) checked=(values.platforms.contains(&platform)) class="size-5 rounded border-slate-300 text-brand-600 sm:size-4">
                            (platform.label())
                        </label>
                    }
                </div>
                <p class="mt-1 text-xs text-slate-500">"None ticked: every platform."</p>
            </fieldset>
        </div>
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn reads_the_form_and_reports_both_bad_dates() {
        let values = ScheduleValues::from_pairs(&pairs(&[
            ("platforms", "ios"),
            ("platforms", "web"),
            ("platforms", "symbian"),
            ("starts_at", "2026-02-01T09:30"),
            ("active", "true"),
        ]));
        assert_eq!(values.platforms, [Platform::Ios, Platform::Web]);
        assert!(values.active);
        let (starts, ends) = values.dates().unwrap();
        assert_eq!(starts.unwrap().to_rfc3339(), "2026-02-01T09:30:00+00:00");
        assert_eq!(ends, None);

        let bad = ScheduleValues::from_pairs(&pairs(&[("starts_at", "x"), ("ends_at", "y")]));
        assert!(!bad.active, "unticked");
        assert!(matches!(bad.dates(), Err(AppError::Validation(f)) if f.len() == 2));
    }
}
