//! The app gets full URLs. Content stores media library images as paths
//! (`/files/public/…`) so it survives a domain change; API responses add the
//! site's `BASE_URL` in front.

use app_domain::files::is_library_path;

const LIBRARY: &str = "/files/public/";

/// `/files/public/…` → `{base}/files/public/…`; any other address as it is.
#[must_use]
pub fn absolute_image(base: &str, url: &str) -> String {
    if is_library_path(url) {
        format!("{base}{url}")
    } else {
        url.to_owned()
    }
}

/// Markdown with library images made absolute: `](/files/public/…)`.
#[must_use]
pub fn absolute_markdown(base: &str, markdown: &str) -> String {
    markdown.replace(&format!("]({LIBRARY}"), &format!("]({base}{LIBRARY}"))
}

/// Rendered Markdown with library images made absolute: `src="/files/public/…"`.
#[must_use]
pub fn absolute_html(base: &str, html: &str) -> String {
    html.replace(
        &format!("src=\"{LIBRARY}"),
        &format!("src=\"{base}{LIBRARY}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://example.com";
    const PATH: &str = "/files/public/2026/12/0190a0a0-0000-7000-8000-000000000001.png";

    #[test]
    fn library_paths_get_the_base_url() {
        assert_eq!(absolute_image(BASE, PATH), format!("{BASE}{PATH}"));
        assert_eq!(
            absolute_image(BASE, "https://cdn.example.com/a.png"),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(
            absolute_markdown(BASE, &format!("![Team]({PATH}) and [About](/about)")),
            format!("![Team]({BASE}{PATH}) and [About](/about)")
        );
        assert_eq!(
            absolute_html(
                BASE,
                &format!("<img src=\"{PATH}\" alt=\"\"><a href=\"/about\">")
            ),
            format!("<img src=\"{BASE}{PATH}\" alt=\"\"><a href=\"/about\">")
        );
    }
}
