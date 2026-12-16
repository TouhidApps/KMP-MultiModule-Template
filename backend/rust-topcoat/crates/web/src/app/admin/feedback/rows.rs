//! `GET /admin/feedback/rows`: table rows for the current filters, plus an
//! infinite-scroll trigger for the next page. Returned without a layout.

use app_domain::feedback::Feedback;
use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params, response::Response, route},
    view::{View, component, view},
};

use super::{FeedbackQuery, HEADERS, feedback_id, status_tone};
use crate::{
    auth::signed_in,
    http::{ResultExt, fragment},
    state::state,
    ui::{PHONE_ONLY, SECONDARY_CELL, badge, date_time, load_more_row},
};

/// Characters of the message shown in the list.
const EXCERPT_CHARS: usize = 140;

#[route(GET)]
pub async fn rows(cx: &Cx) -> Result<Response> {
    let query = query_params::<FeedbackQuery>(cx)?;
    fragment(cx, view! { feedback_rows(query: query) }).await
}

/// The start of the message on one line.
fn excerpt(message: &str) -> String {
    let line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= EXCERPT_CHARS {
        return line;
    }
    let cut: String = line.chars().take(EXCERPT_CHARS).collect();
    format!("{}…", cut.trim_end())
}

/// "Bug · App · Pixel 9 · Android 15 · 1.2.0 (12)".
fn details(feedback: &Feedback) -> String {
    let device = feedback.device.summary();
    let mut parts = vec![feedback.category.label(), feedback.source.label()];
    if !device.is_empty() {
        parts.push(&device);
    }
    if feedback.screenshot_id.is_some() {
        parts.push("screenshot");
    }
    parts.join(" · ")
}

/// Rows for one page. Shared by the full page and the fragment route.
#[component]
pub async fn feedback_rows(cx: &Cx, query: &FeedbackQuery) -> Result<impl View> {
    let page = state(cx)
        .feedback
        .list(&signed_in(cx).actor(), &query.filter()?, &query.page()?)
        .await
        .or_http()?;
    let next_url = page.next_cursor.clone().map(|cursor| {
        let next = FeedbackQuery {
            cursor: Some(cursor),
            ..query.clone()
        };
        href!(rows).query(next).resolve(cx)
    });
    let colspan = u32::try_from(HEADERS.len()).unwrap_or(1);

    Ok(view! {
        if page.items.is_empty() {
            <tr>
                <td colspan=(colspan.to_string()) class="px-4 py-10 text-center text-sm text-slate-500">
                    "No feedback here."
                </td>
            </tr>
        }
        #[key(feedback.id.as_u128())]
        for feedback in &page.items {
            let sender = feedback.answer_to().unwrap_or("Anonymous");
            let sent = date_time(feedback.created_at);
            <tr class="hover:bg-slate-50">
                <td class="px-4 py-3">
                    <a href=(href!(feedback_id::show, feedback_id: feedback.id)) class="font-medium break-words text-slate-900 hover:text-brand-700">
                        (excerpt(&feedback.message))
                    </a>
                    <p class="mt-0.5 text-xs text-slate-500">(details(feedback))</p>
                    <div class=(format!("mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-slate-500 {PHONE_ONLY}"))>
                        badge(label: feedback.status.label(), tone: status_tone(feedback.status))
                        <span class="break-all">(sender)</span>
                        <span>(sent.as_str())</span>
                    </div>
                </td>
                <td class=(format!("px-4 py-3 whitespace-nowrap {SECONDARY_CELL}"))>badge(label: feedback.status.label(), tone: status_tone(feedback.status))</td>
                <td class=(format!("px-4 py-3 break-all text-slate-600 {SECONDARY_CELL}"))>(sender)</td>
                <td class=(format!("px-4 py-3 whitespace-nowrap text-slate-500 {SECONDARY_CELL}"))>(sent.as_str())</td>
            </tr>
        }
        load_more_row(next_url: next_url, colspan: colspan)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpts_are_one_short_line() {
        assert_eq!(
            excerpt("It crashes.\n\nEvery  time."),
            "It crashes. Every time."
        );
        let long = excerpt(&"সাহায্য ".repeat(60));
        assert!(long.ends_with('…') && long.chars().count() <= EXCERPT_CHARS + 1);
    }
}
