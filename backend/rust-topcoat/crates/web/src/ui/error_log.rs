//! What the app error and server error pages share.

use app_domain::shared::ErrorStatus;
use chrono::{DateTime, Utc};
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

use super::{Tone, badge, date_time};

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";

/// The badge tone of a status.
#[must_use]
pub fn error_tone(status: ErrorStatus) -> Tone {
    match status {
        ErrorStatus::Open => Tone::Warning,
        ErrorStatus::Resolved => Tone::Success,
        ErrorStatus::Ignored => Tone::Neutral,
    }
}

/// What a button does, from the status it moves to.
fn action(status: ErrorStatus) -> &'static str {
    match status {
        ErrorStatus::Open => "Open again",
        ErrorStatus::Resolved => "Resolve",
        ErrorStatus::Ignored => "Ignore",
    }
}

/// The status and one button per other status, which post `status` to `url`
/// and swap this card with the answer.
#[component]
pub async fn error_status_card(
    cx: &Cx,
    status: ErrorStatus,
    changed_at: Option<DateTime<Utc>>,
    changed_by: Option<&str>,
    opened_again: &str,
    url: &str,
    can_manage: bool,
    note: &str,
) -> Result<impl View> {
    let changed = match (changed_at, changed_by) {
        (Some(at), Some(by)) => format!("Changed {} by {by}", date_time(at)),
        (Some(at), None) => format!("Opened again {}: {opened_again}", date_time(at)),
        _ => "Not handled yet".to_owned(),
    };
    Ok(view! {
        <section id="error-status" class=(CARD)>
            <div class="flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold">"Status"</h2>
                badge(label: status.label(), tone: error_tone(status))
            </div>
            <p class="mt-2 text-xs break-words text-slate-500">(changed)</p>
            if can_manage {
                <form method="post" action=(url) hx-post=(url) hx-target="#error-status" hx-swap="outerHTML" class="mt-4 grid gap-2">
                    for other in ErrorStatus::ALL {
                        if other != status {
                            <button type="submit" name="status" value=(other.as_str()) class="rounded-lg px-4 py-3 text-sm font-semibold ring-1 ring-slate-300 hover:bg-slate-50 sm:py-2">(action(other))</button>
                        }
                    }
                </form>
                <p class="mt-3 text-xs text-slate-500">(note)</p>
            }
        </section>
    })
}
