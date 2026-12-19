//! Simple charts in HTML and CSS, without a chart library.

use chrono::NaiveDate;
use topcoat::{
    Result,
    context::Cx,
    view::{View, component, view},
};

use super::number;

const CARD: &str = "rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:p-6";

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
/// screen reader gets the same numbers as a table. Pass `distinct` when the
/// days can't be added up, such as people: one can be active on many days.
#[component]
pub async fn day_chart(
    cx: &Cx,
    title: &str,
    days: &[(NaiveDate, u64)],
    #[default] distinct: bool,
) -> Result<impl View> {
    let most = days.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let total: u64 = days.iter().map(|(_, count)| *count).sum();
    let length = days.len();
    let summary = if distinct {
        format!("{length} days · most in a day {}", number(most))
    } else {
        format!(
            "{} in {length} days · most in a day {}",
            number(total),
            number(most)
        )
    };
    let label = |day: Option<&(NaiveDate, u64)>| {
        day.map(|(day, _)| day.format("%-d %b").to_string())
            .unwrap_or_default()
    };
    let (first, last) = (label(days.first()), label(days.last()));
    Ok(view! {
        <section class=(CARD)>
            <div class="flex items-baseline justify-between gap-2">
                <h2 class="text-sm font-semibold">(title)</h2>
                <p class="text-xs text-slate-500">(summary)</p>
            </div>
            <div aria-hidden="true">
                <div class="mt-4 flex h-32 items-end border-b border-slate-200">
                    for (day, count) in days {
                        <div class="group relative flex h-full flex-1 items-end justify-center px-px">
                            <div class="w-full max-w-6 rounded-t bg-brand-600 group-hover:bg-brand-700" style=(format!("height: {}%", bar_percent(*count, most)))></div>
                            <div class="theme-fixed pointer-events-none absolute bottom-full z-10 mb-1 hidden rounded bg-slate-900 px-2 py-1 text-xs whitespace-nowrap text-white group-hover:block">
                                (day.format("%-d %b").to_string()) ": " (number(*count))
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

/// Names with their counts and a bar each, most first. `note` says what is
/// counted and since when.
#[component]
pub async fn share_list(
    cx: &Cx,
    title: &str,
    note: &str,
    rows: &[(String, u64)],
) -> Result<impl View> {
    let most = rows.first().map_or(0, |(_, count)| *count);
    Ok(view! {
        <section class=(CARD)>
            <h2 class="text-sm font-semibold">(title)</h2>
            <p class="mt-1 text-xs text-slate-500">(note)</p>
            if rows.is_empty() {
                <p class="mt-3 text-sm text-slate-500">"None in these days."</p>
            }
            <ul class="mt-3 space-y-3">
                for (name, count) in rows {
                    <li>
                        <div class="flex justify-between gap-2 text-sm">
                            <span class="break-all">(name.as_str())</span>
                            <span class="tabular-nums text-slate-600">(number(*count))</span>
                        </div>
                        <div class="mt-1 h-1.5 rounded-full bg-slate-100" aria-hidden="true">
                            <div class="h-full rounded-full bg-brand-600" style=(format!("width: {}%", bar_percent(*count, most)))></div>
                        </div>
                    </li>
                }
            </ul>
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
