//! Settings every project needs, shown under "General". Most are public:
//! the app's About and Help screens read them through remote config, so a
//! team edits them here instead of in `core/common/.../Const.kt`.

use super::model::{SettingDef, SettingKind};

pub const COMPANY_NAME: SettingDef = SettingDef {
    key: "settings.company_name",
    label: "Company name",
    help: "Shown in the app's About screen and in the copyright line.",
    kind: SettingKind::Text { max_chars: 80 },
    default: "",
    public: true,
};

pub const SUPPORT_EMAIL: SettingDef = SettingDef {
    key: "settings.support_email",
    label: "Support email",
    help: "Where users write for help. Leave empty to hide it.",
    kind: SettingKind::Email,
    default: "",
    public: true,
};

pub const WEBSITE_URL: SettingDef = SettingDef {
    key: "settings.website_url",
    label: "Website",
    help: "Opened from the app's About screen.",
    kind: SettingKind::Url,
    default: "",
    public: true,
};

pub const DEFAULT_LANGUAGE: SettingDef = SettingDef {
    key: "settings.default_language",
    label: "Default language",
    help: "Used until a user picks one in the app.",
    kind: SettingKind::Choice {
        options: &[("en", "English"), ("bn", "বাংলা (Bangla)")],
    },
    default: "en",
    public: true,
};

pub const ABOUT_TEXT: SettingDef = SettingDef {
    key: "settings.about_text",
    label: "About text",
    help: "What the app does, in a few sentences.",
    kind: SettingKind::Translated {
        max_chars: 1000,
        multiline: true,
    },
    default: "",
    public: true,
};

pub const SHOW_DISCLAIMER: SettingDef = SettingDef {
    key: "settings.show_disclaimer",
    label: "Show the disclaimer",
    help: "Shows the text below on the app's About screen.",
    kind: SettingKind::Toggle,
    default: "false",
    public: true,
};

pub const DISCLAIMER: SettingDef = SettingDef {
    key: "settings.disclaimer",
    label: "Disclaimer",
    help: "For example: \"Not affiliated with any government agency.\"",
    kind: SettingKind::Translated {
        max_chars: 1000,
        multiline: true,
    },
    default: "",
    public: true,
};

pub const ALL: &[SettingDef] = &[
    COMPANY_NAME,
    SUPPORT_EMAIL,
    WEBSITE_URL,
    DEFAULT_LANGUAGE,
    ABOUT_TEXT,
    SHOW_DISCLAIMER,
    DISCLAIMER,
];
