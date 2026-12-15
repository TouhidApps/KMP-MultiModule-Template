//! The Markdown that admins may write in pages (and, later, legal texts).
//!
//! A small, safe subset, so the same text renders the same way on the
//! website and in the app, and can never carry a script:
//!
//! - headings `##` and `###` (the page title is the only `#`)
//! - paragraphs, line breaks, `---`, block quotes
//! - bullet and numbered lists
//! - `**bold**`, `*italic*`, `` `code` `` and code blocks
//! - links to `https:`, `mailto:`, a page of this site (`/about`) or a
//!   heading on the same page (`#contact`)
//! - images `![description](…)` from an `https://` address or the media
//!   library (`/files/public/…`)
//!
//! Not allowed: raw HTML, other images, tables and other headings. [`check_markdown`] names the first problem and its line.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

use super::is_image_url;

/// The parser options used to check and to render, so both agree.
#[must_use]
pub fn markdown_options() -> Options {
    // No tables, footnotes, strikethrough or task lists: they would parse as
    // plain text, which is what an admin sees in the preview.
    Options::empty()
}

/// Whether a link target is allowed: `https:`, `mailto:`, a path on this
/// site (`/about`, not `//host`) or an anchor (`#part`).
#[must_use]
pub fn is_allowed_link(url: &str) -> bool {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || (url.starts_with('/') && !url.starts_with("//") && !url.contains('\\'))
        || url.starts_with('#')
}

/// `Ok` when `source` uses only the allowed subset; otherwise the first
/// problem, as "Line 3: HTML is not allowed; use Markdown".
pub fn check_markdown(source: &str) -> Result<(), String> {
    for (event, range) in Parser::new_ext(source, markdown_options()).into_offset_iter() {
        let problem = match &event {
            Event::Html(_) | Event::InlineHtml(_) => Some("HTML is not allowed; use Markdown"),
            Event::Start(Tag::Image { dest_url, .. }) if !is_image_url(dest_url.trim()) => {
                Some("images must be https:// addresses or media library images")
            }
            Event::Start(Tag::Heading { level, .. })
                if !matches!(level, HeadingLevel::H2 | HeadingLevel::H3) =>
            {
                Some("use ## or ### for headings; the page title is the only #")
            }
            Event::Start(Tag::Link { dest_url, .. }) if !is_allowed_link(dest_url) => {
                Some("links must start with https://, mailto:, / or #")
            }
            _ => None,
        };
        if let Some(problem) = problem {
            let line = source[..range.start].matches('\n').count() + 1;
            return Err(format!("Line {line}: {problem}."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_subset_passes() {
        let text = "Intro with **bold**, *italic* and `code`.\n\n\
                    ## Contact\n\n### Email\n\n\
                    - [Write to us](mailto:hi@example.com)\n\
                    - [Our site](https://example.com)\n\
                    - [About](/about) and [up](#contact)\n\n\
                    1. one\n2. two\n\n> quoted\n\n---\n\n```\nblock\n```\n\n\
                    ![Map](https://cdn.example.com/map.png)\n\n\
                    ![Team](/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.webp)\n";

        assert_eq!(check_markdown(text), Ok(()));
    }

    #[test]
    fn each_problem_is_named_with_its_line() {
        let cases = [
            (
                "ok\n\n<script>alert(1)</script>",
                "Line 3: HTML is not allowed",
            ),
            ("Hi <b>there</b>", "Line 1: HTML is not allowed"),
            ("ok\n![logo](http://example.com/a.png)", "Line 2: images"),
            ("![x](javascript:alert(1))", "Line 1: images"),
            ("# Title", "Line 1: use ## or ###"),
            ("#### Small", "Line 1: use ## or ###"),
            ("[x](javascript:alert(1))", "Line 1: links must"),
            ("[x](http://example.com)", "Line 1: links must"),
            ("[x](//evil.example)", "Line 1: links must"),
            ("[x](data:text/html,hi)", "Line 1: links must"),
        ];

        for (text, expected) in cases {
            let error = check_markdown(text).unwrap_err();
            assert!(error.starts_with(expected), "{text:?} gave {error:?}");
        }
    }

    #[test]
    fn tables_are_plain_text_not_tables() {
        assert_eq!(check_markdown("| a | b |\n|---|---|\n| 1 | 2 |"), Ok(()));
    }
}
