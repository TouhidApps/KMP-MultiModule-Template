//! Hides personal data and secrets in error texts. The app masks first
//! (`LogRedactor`); this catches old versions and mistakes. It is a safety
//! net, not permission to log such data.

use std::sync::LazyLock;

use regex::Regex;

/// Applied in order; `$1` keeps the part that says what was hidden.
static RULES: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        // Query strings and fragments carry tokens and search texts.
        (r#"(https?://[^\s?#"']+)[?#][^\s"')]+"#, "$1?***"),
        (r"(?i)\b(bearer|basic)\s+[a-z0-9._~+/=-]{8,}", "$1 ***"),
        // JSON Web Tokens.
        (r"\beyJ[\w-]+\.[\w-]+\.[\w-]*", "***"),
        (
            r#"(?i)\b([\w-]*(?:password|passwd|token|secret|api[_-]?key)|otp|pin|pwd)("?\s*[:=]\s*"?)[^\s"&,;{}]+"#,
            "$1$2***",
        ),
        (r"[\w.%+-]+@[\w-]+(?:\.[\w-]+)+", "***@***"),
        // The user name in a desktop path.
        (r"(?i)([/\\]users[/\\]|/home/)[^/\\\s]+", "$1***"),
        // Cards, then phone numbers and other long numbers.
        (r"\b\d{4}(?:[ -]\d{4}){2}[ -]\d{2,7}\b", "***"),
        (r"\+\d[\d -]{7,16}\d", "+***"),
        (r"\b\d{9,}\b", "***"),
        (r"\b\d{1,3}(?:\.\d{1,3}){3}\b", "***"),
    ]
    .into_iter()
    .map(|(pattern, with)| (Regex::new(pattern).expect("valid pattern"), with))
    .collect()
});

/// Words with a number: ids, offsets, sizes, dates.
static NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\S*\d\S*").expect("valid pattern"));

/// The text with every word that holds a number as `#`, so the same error
/// about another record compares equal.
#[must_use]
pub fn without_numbers(text: &str) -> String {
    NUMBERED.replace_all(text, "#").into_owned()
}

/// Masked text without control characters, cut to `max` characters.
#[must_use]
pub fn masked_text(value: &str, max: usize) -> Option<String> {
    let clean: String = value
        .replace("\r\n", "\n")
        .chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect();
    let cut: String = mask(clean.trim()).chars().take(max).collect();
    (!cut.is_empty()).then_some(cut)
}

fn mask(text: &str) -> String {
    RULES.iter().fold(text.to_owned(), |text, (pattern, with)| {
        pattern.replace_all(&text, *with).into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::mask;

    #[test]
    fn personal_data_and_secrets_are_hidden() {
        for (text, expected) in [
            ("No user ada.l+x@example.co.uk here", "No user ***@*** here"),
            ("ব্যবহারকারী ada@example.com নেই", "ব্যবহারকারী ***@*** নেই"),
            (
                "Authorization: Bearer abc.DEF-123456",
                "Authorization: Bearer ***",
            ),
            ("got eyJhbGci.eyJzdWIi.c2ln back", "got *** back"),
            (
                r#"{"accessToken":"s3cr3t","id":4}"#,
                r#"{"accessToken":"***","id":4}"#,
            ),
            ("password=hunter2&x=1", "password=***&x=1"),
            (
                "GET https://a.bd/api/v1/me?q=ada#top failed",
                "GET https://a.bd/api/v1/me?*** failed",
            ),
            ("call +880 1712-345678 or 01712345678", "call +*** or ***"),
            ("card 4242 4242 4242 4242", "card ***"),
            (
                "/Users/ada/app.db and C:\\Users\\ada\\app.db",
                "/Users/***/app.db and C:\\Users\\***\\app.db",
            ),
            ("from 203.0.113.7", "from ***"),
        ] {
            assert_eq!(mask(text), expected);
        }
    }

    #[test]
    fn what_a_developer_needs_stays() {
        for text in [
            "Expected 'id' at offset 1204, line 3",
            "at bd.kmp.profile.ProfileMapper.toDomain(ProfileMapper.kt:42)",
            "at 3   App  0x0000000104030201  kfun:bd.kmp.Foo#bar(){} + 123",
            "Unexpected JSON token at offset 5",
            "HTTP 500 from /api/v1/profile in version 1.2.0",
        ] {
            assert_eq!(mask(text), text);
        }
    }
}
