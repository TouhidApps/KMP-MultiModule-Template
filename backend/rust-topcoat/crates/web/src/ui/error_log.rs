//! What the app error and server error pages share.

use app_domain::shared::ErrorStatus;
use chrono::{DateTime, NaiveDate, Utc};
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

/// `count` as a whole percentage of `most`; at least 1 when there is any,
/// so a small bar stays visible.
#[must_use]
pub fn bar_percent(count: u64, most: u64) -> u64 {
    if count == 0 {
        0
    } else {
        (count * 100 / most.max(1)).max(1)
    }
}

/// One bar per day. Each column is the hover target of its tooltip, and a
/// screen reader gets the same numbers as a table.
#[component]
pub async fn day_chart(cx: &Cx, title: &str, days: &[(NaiveDate, u64)]) -> Result<impl View> {
    let most = days.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let total: u64 = days.iter().map(|(_, count)| *count).sum();
    let label = |day: Option<&(NaiveDate, u64)>| {
        day.map(|(day, _)| day.format("%-d %b").to_string())
            .unwrap_or_default()
    };
    let (first, last) = (label(days.first()), label(days.last()));
    Ok(view! {
        <section class=(CARD)>
            <div class="flex items-baseline justify-between gap-2">
                <h2 class="text-sm font-semibold">(title)</h2>
                <p class="text-xs text-slate-500">(total.to_string()) " in " (days.len().to_string()) " days · most in a day " (most.to_string())</p>
            </div>
            <div aria-hidden="true">
                <div class="mt-4 flex h-32 items-end border-b border-slate-200">
                    for (day, count) in days {
                        <div class="group relative flex h-full flex-1 items-end justify-center px-px">
                            <div class="w-full max-w-6 rounded-t bg-brand-600 group-hover:bg-brand-700" style=(format!("height: {}%", bar_percent(*count, most)))></div>
                            <div class="pointer-events-none absolute bottom-full z-10 mb-1 hidden rounded bg-slate-900 px-2 py-1 text-xs whitespace-nowrap text-white group-hover:block">
                                (day.format("%-d %b").to_string()) ": " (count.to_string())
                            </div>
                        </div>
                    }
                </div>
                <div class="mt-1 flex justify-between text-xs text-slate-500">
                    <span>(first)</span>
                    <span>(last)</span>
                </div>
            </div>
            <table class="sr-only">
                <caption>(title) " (UTC)"</caption>
                <thead><tr><th>"Day"</th><th>"Count"</th></tr></thead>
                <tbody>
                    for (day, count) in days {
                        <tr><td>(day.to_string())</td><td>(count.to_string())</td></tr>
                    }
                </tbody>
            </table>
        </section>
    })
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

#[cfg(test)]
mod tests {
    use super::bar_percent;

    #[test]
    fn small_bars_stay_visible() {
        assert_eq!(bar_percent(0, 1_000), 0);
        assert_eq!(bar_percent(1, 1_000), 1);
        assert_eq!(bar_percent(1_000, 1_000), 100);
        assert_eq!(bar_percent(0, 0), 0);
    }
}
