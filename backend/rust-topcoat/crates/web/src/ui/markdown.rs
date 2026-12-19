//! Renders the admin-written Markdown subset (`app_domain::shared::check_markdown`)
//! to HTML for the website, the admin preview and the app API.
//!
//! Saved text has passed the check, but the renderer does not rely on it:
//! raw HTML is shown as text, images from other places as their
//! description, disallowed links as plain text, and other heading levels
//! become `##` or `###`. Allowed images (`https://` or the media library)
//! load lazily. Headings get
//! an `id`, so `/about#contact` links to them.

use std::collections::BTreeSet;

use app_domain::shared::{is_allowed_link, is_image_url, markdown_options};
use pulldown_cmark::{CowStr, Event, HeadingLevel, Parser, Tag, TagEnd, html};
use topcoat::{
    Result,
    context::Cx,
    view::{Unescaped, View, component, view},
};

/// Typography for rendered Markdown (headings, lists, links, quotes, code).
pub const PROSE: &str = "theme-fixed-pre space-y-5 text-base leading-7 text-slate-700 break-words \
    [&_h2]:mt-10 [&_h2]:scroll-mt-24 [&_h2]:text-xl [&_h2]:font-semibold [&_h2]:text-slate-900 \
    [&_h3]:mt-8 [&_h3]:scroll-mt-24 [&_h3]:text-lg [&_h3]:font-semibold [&_h3]:text-slate-900 \
    [&_ul]:list-disc [&_ul]:space-y-2 [&_ul]:pl-6 [&_ol]:list-decimal [&_ol]:space-y-2 [&_ol]:pl-6 \
    [&_a]:font-medium [&_a]:text-brand-700 [&_a]:underline [&_a]:underline-offset-2 hover:[&_a]:text-brand-800 \
    [&_strong]:font-semibold [&_strong]:text-slate-900 \
    [&_blockquote]:border-l-4 [&_blockquote]:border-brand-200 [&_blockquote]:pl-4 [&_blockquote]:text-slate-600 \
    [&_code]:rounded [&_code]:bg-slate-100 [&_code]:px-1 [&_code]:py-0.5 [&_code]:text-sm \
    [&_pre]:overflow-x-auto [&_pre]:rounded-lg [&_pre]:bg-slate-900 [&_pre]:p-4 [&_pre]:text-slate-100 \
    [&_pre_code]:bg-transparent [&_pre_code]:p-0 [&_hr]:my-8 [&_hr]:border-slate-200 \
    [&_img]:h-auto [&_img]:max-w-full [&_img]:rounded-lg";

/// Safe HTML for `source`.
#[must_use]
pub fn markdown_html(source: &str) -> String {
    let events: Vec<Event<'_>> = Parser::new_ext(source, markdown_options()).collect();
    let ids = heading_ids(&events);
    let mut next_id = ids.into_iter();
    let mut skipped_links = 0_usize;
    // An allowed image being read: its address and description so far.
    let mut image: Option<(String, String)> = None;
    let mut safe = Vec::with_capacity(events.len());

    for event in events {
        if let Some((_, alt)) = image.as_mut() {
            match event {
                Event::End(TagEnd::Image) => {
                    let (src, alt) = image.take().unwrap_or_default();
                    safe.push(Event::Html(image_tag(&src, &alt).into()));
                }
                Event::Text(text)
                | Event::Code(text)
                | Event::InlineHtml(text)
                | Event::Html(text) => alt.push_str(&text),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Html(raw) | Event::InlineHtml(raw) => safe.push(Event::Text(raw)),
            Event::Start(Tag::Image { ref dest_url, .. }) if is_image_url(dest_url.trim()) => {
                image = Some((dest_url.trim().to_owned(), String::new()));
            }
            Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => {}
            Event::Start(Tag::Link { ref dest_url, .. }) if !is_allowed_link(dest_url) => {
                skipped_links += 1;
            }
            Event::End(TagEnd::Link) if skipped_links > 0 => skipped_links -= 1,
            Event::Start(Tag::Heading {
                level,
                classes,
                attrs,
                ..
            }) => safe.push(Event::Start(Tag::Heading {
                level: allowed_level(level),
                id: next_id.next().map(CowStr::from),
                classes,
                attrs,
            })),
            Event::End(TagEnd::Heading(level)) => {
                safe.push(Event::End(TagEnd::Heading(allowed_level(level))));
            }
            other => safe.push(other),
        }
    }

    let mut out = String::with_capacity(source.len() * 3 / 2);
    html::push_html(&mut out, safe.into_iter());
    out
}

/// `<img>` for an allowed address, every attribute escaped.
fn image_tag(src: &str, alt: &str) -> String {
    format!(
        "<img src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\">",
        escape_attribute(src),
        escape_attribute(alt)
    )
}

fn escape_attribute(text: &str) -> String {
    text.chars()
        .fold(String::with_capacity(text.len()), |mut out, c| {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                '\'' => out.push_str("&#39;"),
                other => out.push(other),
            }
            out
        })
}

fn allowed_level(level: HeadingLevel) -> HeadingLevel {
    match level {
        HeadingLevel::H1 | HeadingLevel::H2 => HeadingLevel::H2,
        _ => HeadingLevel::H3,
    }
}

/// One unique id per heading, from its text: "Contact us" → `contact-us`,
/// Bangla kept as is; `section-2` when a heading has no letters.
fn heading_ids(events: &[Event<'_>]) -> Vec<String> {
    let mut ids = Vec::new();
    let mut used = BTreeSet::new();
    let mut text: Option<String> = None;
    for event in events {
        match event {
            Event::Start(Tag::Heading { .. }) => text = Some(String::new()),
            Event::Text(part) | Event::Code(part) => {
                if let Some(text) = text.as_mut() {
                    text.push_str(part);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                let base = slugify(&text.take().unwrap_or_default());
                let base = if base.is_empty() {
                    format!("section-{}", ids.len() + 1)
                } else {
                    base
                };
                let mut id = base.clone();
                let mut n = 2;
                while !used.insert(id.clone()) {
                    id = format!("{base}-{n}");
                    n += 1;
                }
                ids.push(id);
            }
            _ => {}
        }
    }
    ids
}

fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_whitespace() || c.is_ascii_punctuation() {
            if !slug.is_empty() && !slug.ends_with('-') {
                slug.push('-');
            }
        } else {
            slug.push(c);
        }
    }
    slug.trim_end_matches('-').to_owned()
}

/// Rendered Markdown with [`PROSE`] typography.
#[component]
pub async fn prose(cx: &Cx, source: &str) -> Result<impl View> {
    let html = Unescaped::new_unchecked(markdown_html(source));
    Ok(view! {
        <div class=(PROSE)>(html)</div>
    })
}

#[cfg(test)]
mod tests {
    use super::markdown_html;

    #[test]
    fn the_subset_renders_with_heading_ids() {
        let html = markdown_html(
            "Hi **there**.\n\n## Contact us\n\n- [Mail](mailto:a@example.com)\n\n## Contact us\n\n### আমাদের কথা",
        );

        assert!(html.contains("<p>Hi <strong>there</strong>.</p>"), "{html}");
        assert!(
            html.contains("<h2 id=\"contact-us\">Contact us</h2>"),
            "{html}"
        );
        assert!(html.contains("<h2 id=\"contact-us-2\">"), "{html}");
        assert!(html.contains("<h3 id=\"আমাদের-কথা\">"), "{html}");
        assert!(
            html.contains("<a href=\"mailto:a@example.com\">Mail</a>"),
            "{html}"
        );
    }

    #[test]
    fn unsafe_input_never_becomes_markup() {
        let html = markdown_html(
            "<script>alert(1)</script>\n\nHi <img src=x onerror=alert(1)>\n\n\
             [click](javascript:alert(1)) ![logo](http://example.com/a.png)\n\n\
             ![x](javascript:alert(1))\n\n# Big",
        );

        assert!(!html.contains("<script"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("javascript:"), "{html}");
        assert!(html.contains("&lt;script&gt;"), "{html}");
        assert!(html.contains("click"), "link text stays: {html}");
        assert!(html.contains("logo"), "image description stays: {html}");
        assert!(html.contains("<h2 id=\"big\">Big</h2>"), "{html}");
    }

    #[test]
    fn allowed_images_render_lazily_with_escaped_attributes() {
        let html = markdown_html(
            "![A \"quoted\" <map>](https://cdn.example.com/map.png)\n\n\
             ![Team](/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.webp)",
        );

        assert!(
            html.contains(
                "<img src=\"https://cdn.example.com/map.png\" alt=\"A &quot;quoted&quot; &lt;map&gt;\" loading=\"lazy\" decoding=\"async\">"
            ),
            "{html}"
        );
        assert!(
            html.contains("src=\"/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.webp\" alt=\"Team\""),
            "{html}"
        );
    }
}
