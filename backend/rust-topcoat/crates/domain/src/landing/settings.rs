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

pub const ALL: &[SettingDef] = &[APP_ADS_TXT];
