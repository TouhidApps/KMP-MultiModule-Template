use std::{collections::BTreeMap, str::FromStr};

use app_core::error::AppError;
use chrono::NaiveDate;

/// Different things kept in memory between two saves. New ones beyond it
/// are not counted.
const MAX_WAITING: usize = 5_000;
const MAX_HOST_CHARS: usize = 100;
const MAX_UTM_CHARS: usize = 40;
const MAX_PATH_CHARS: usize = 200;
/// The source of visits without a referrer: a typed address, a bookmark, or
/// an app that does not say.
const DIRECT: &str = "(direct)";

/// What is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WebKind {
    /// Every page sent; the name is its path.
    View,
    /// Page views from outside the site; the name is the page they came to.
    Visit,
    /// Where a visit came from: a site, `utm_source` or `(direct)`.
    Source,
    /// `utm_source / utm_medium / utm_campaign` of a visit.
    Campaign,
    /// A click on a store button; the name is the platform.
    StoreClick,
}

impl WebKind {
    pub const ALL: [Self; 5] = [
        Self::View,
        Self::Visit,
        Self::Source,
        Self::Campaign,
        Self::StoreClick,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Visit => "visit",
            Self::Source => "source",
            Self::Campaign => "campaign",
            Self::StoreClick => "store_click",
        }
    }
}

impl FromStr for WebKind {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or_else(|| AppError::internal(format!("unknown web count kind `{value}`")))
    }
}

/// Counts per day, kind and name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebCounts(pub BTreeMap<(NaiveDate, WebKind, String), u64>);

impl WebCounts {
    pub(super) fn add(&mut self, day: NaiveDate, kind: WebKind, name: String, count: u64) {
        let key = (day, kind, name);
        if self.0.len() < MAX_WAITING || self.0.contains_key(&key) {
            *self.0.entry(key).or_default() += count;
        }
    }
}

/// What a request says about the browser. Only used to decide whether to
/// count, never stored.
#[derive(Debug, Clone, Copy, Default)]
pub struct Client<'a> {
    pub user_agent: Option<&'a str>,
    /// The browser asks not to be tracked (`Sec-GPC: 1` or `DNT: 1`).
    /// Nothing here tracks anyone, but the answer to "don't" is "no".
    pub opted_out: bool,
}

/// Words in the names of crawlers, link previews, monitors and scripts that
/// otherwise look like a browser.
const ROBOT_WORDS: [&str; 10] = [
    "bot",
    "crawl",
    "spider",
    "slurp",
    "preview",
    "headless",
    "lighthouse",
    "monitor",
    "uptime",
    "facebookexternalhit",
];

impl Client<'_> {
    /// A browser of a person who did not opt out. Robots that pretend to be
    /// a browser are still counted.
    #[must_use]
    pub fn counts(&self) -> bool {
        // Every browser starts like this for historical reasons; scripts and
        // libraries use their own name.
        let agent = self.user_agent.unwrap_or_default().to_lowercase();
        let browser = agent.starts_with("mozilla/") || agent.starts_with("opera/");
        // CUBOT makes phones.
        let agent = agent.replace("cubot", "");
        browser && !self.opted_out && !ROBOT_WORDS.iter().any(|word| agent.contains(word))
    }
}

/// The campaign parameters of a link.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Utm {
    pub source: Option<String>,
    pub medium: Option<String>,
    pub campaign: Option<String>,
}

/// One page sent to a browser.
#[derive(Debug, Clone, Default)]
pub struct PageView<'a> {
    pub path: &'a str,
    pub referrer: Option<&'a str>,
    /// The names this site is reached by.
    pub own_hosts: Vec<&'a str>,
    pub utm: Utm,
}

/// `https://www.Google.com:443/search?q=x` → `google.com`.
fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = host.split(':').next()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let valid = !host.is_empty()
        && host.len() <= MAX_HOST_CHARS
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
    valid.then(|| host.to_owned())
}

/// A campaign name: lower case, with `-` for spaces and nothing else odd.
fn utm(value: Option<&String>) -> Option<String> {
    let clean: String = value?
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' { '-' } else { c })
        .filter(|c| c.is_alphanumeric() || "._-".contains(*c))
        .take(MAX_UTM_CHARS)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

impl PageView<'_> {
    /// What this view adds one to.
    pub(super) fn counted(&self) -> Vec<(WebKind, String)> {
        let path: String = self.path.chars().take(MAX_PATH_CHARS).collect();
        let mut counted = vec![(WebKind::View, path.clone())];
        let from = self.referrer.and_then(host_of);
        let inside = from.as_ref().is_some_and(|from| {
            self.own_hosts
                .iter()
                .any(|own| host_of(own).as_ref() == Some(from))
        });
        if inside {
            return counted;
        }
        counted.push((WebKind::Visit, path));
        let source = utm(self.utm.source.as_ref());
        let campaign: Vec<String> = [
            source.clone(),
            utm(self.utm.medium.as_ref()),
            utm(self.utm.campaign.as_ref()),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !campaign.is_empty() {
            counted.push((WebKind::Campaign, campaign.join(" / ")));
        }
        let source = source.or(from).unwrap_or_else(|| DIRECT.to_owned());
        counted.push((WebKind::Source, source));
        counted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "Mozilla/5.0 (Linux; Android 16) Chrome/140.0 Mobile Safari/537.36";

    #[test]
    fn only_browsers_that_did_not_opt_out_count() {
        for (user_agent, counts) in [
            (Some(CHROME), true),
            (
                Some("Mozilla/5.0 (Linux; Android 14; CUBOT P80) Chrome/140.0"),
                true,
            ),
            (
                Some("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"),
                false,
            ),
            (Some("Mozilla/5.0 HeadlessChrome/140.0"), false),
            (Some("WhatsApp/2.24"), false),
            (Some("curl/8.7.1"), false),
            (None, false),
        ] {
            let client = Client {
                user_agent,
                opted_out: false,
            };
            assert_eq!(client.counts(), counts, "{user_agent:?}");
        }
        let opted_out = Client {
            user_agent: Some(CHROME),
            opted_out: true,
        };
        assert!(!opted_out.counts());
    }

    fn counted(referrer: Option<&str>, utm: [&str; 3]) -> Vec<String> {
        let part = |value: &str| (!value.is_empty()).then(|| value.to_owned());
        PageView {
            path: "/faq",
            referrer,
            own_hosts: vec!["localhost:3000", "https://www.kmp.bd"],
            utm: Utm {
                source: part(utm[0]),
                medium: part(utm[1]),
                campaign: part(utm[2]),
            },
        }
        .counted()
        .into_iter()
        .map(|(kind, name)| format!("{} {name}", kind.as_str()))
        .collect()
    }

    #[test]
    fn links_inside_the_site_are_not_a_new_visit() {
        for inside in ["http://localhost:3000/", "https://kmp.bd/about?x=1"] {
            let counted = counted(Some(inside), ["news", "", ""]);
            assert_eq!(counted, ["view /faq"], "{inside}");
        }
    }

    #[test]
    fn a_visit_has_one_source_and_maybe_a_campaign() {
        for (referrer, source) in [
            (
                Some("https://www.Google.com:443/search?q=ada@example.com"),
                "google.com",
            ),
            (
                Some("android-app://com.google.android.gm/"),
                "com.google.android.gm",
            ),
            (Some("https://user:secret@example.com"), "example.com"),
            (Some("https://<script>"), "(direct)"),
            (Some("https://kmp.bd.evil.com/"), "kmp.bd.evil.com"),
            (None, "(direct)"),
        ] {
            let counted = counted(referrer, ["", "", ""]);
            let source = format!("source {source}");
            assert_eq!(counted, ["view /faq", "visit /faq", source.as_str()]);
        }
        assert_eq!(
            counted(
                Some("https://mail.example.com/"),
                ["News Letter", "email", "spring<b>"]
            )[2..],
            [
                "campaign news-letter / email / springb",
                "source news-letter"
            ]
        );
    }

    #[test]
    fn memory_is_bounded() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let mut counts = WebCounts::default();
        for number in 0..=MAX_WAITING {
            counts.add(day, WebKind::Source, number.to_string(), 1);
        }
        counts.add(day, WebKind::Source, "0".into(), 1);
        assert_eq!(counts.0.len(), MAX_WAITING);
        assert_eq!(counts.0[&(day, WebKind::Source, "0".into())], 2);
    }
}
