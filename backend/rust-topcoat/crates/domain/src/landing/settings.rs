//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

/// Served as `/app-ads.txt` when not empty. Ad networks (`AdMob` and others)
/// read it on the developer website set in the stores, to check who may
/// sell ads in the app.
pub const APP_ADS_TXT: SettingDef = SettingDef {
    key: "landing.app_ads_txt",
    label: "app-ads.txt",
    help: "Paste the lines your ad network gives you, one seller per line. Empty: the site has no app-ads.txt. Only needed when the app shows ads.",
    kind: SettingKind::LongText { max_chars: 10_000 },
    default: "",
    public: false,
};

/// A Google Analytics 4 measurement ID. When set, the website asks
/// visitors first (the cookie banner) and loads Google's script only for
/// those who accept.
pub const GOOGLE_ANALYTICS_ID: SettingDef = SettingDef {
    key: "landing.google_analytics_id",
    label: "Google Analytics ID",
    help: "The measurement ID, such as G-ABC123DEF4. The website then asks visitors about analytics cookies and loads Google Analytics only for those who accept. Empty: no banner and no third-party code. The site's own visit counts work either way.",
    kind: SettingKind::Pattern {
        pattern: GOOGLE_ANALYTICS_PATTERN,
        error: "Enter a Google Analytics ID such as G-ABC123DEF4.",
    },
    default: "",
    public: false,
};

const GOOGLE_ANALYTICS_PATTERN: &str = "G-[A-Z0-9]{4,15}";

/// Whether `id` is a measurement ID, safe to put in a script's address.
#[must_use]
pub fn is_google_analytics_id(id: &str) -> bool {
    id.strip_prefix("G-").is_some_and(|rest| {
        (4..=15).contains(&rest.len())
            && rest
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    })
}

pub const ALL: &[SettingDef] = &[APP_ADS_TXT, GOOGLE_ANALYTICS_ID];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_measurement_ids_are_accepted() {
        for good in ["G-ABC123DEF4", "G-TEST1234", ""] {
            assert!(GOOGLE_ANALYTICS_ID.parse(good).is_ok(), "{good}");
        }
        for bad in [
            "UA-1234-1",
            "G-abc123",
            "G-1",
            "G-ABC\"><script>",
            "x G-ABC1234",
        ] {
            assert!(GOOGLE_ANALYTICS_ID.parse(bad).is_err(), "{bad}");
            assert!(!is_google_analytics_id(bad), "{bad}");
        }
        assert!(is_google_analytics_id("G-TEST1234"));
    }
}
