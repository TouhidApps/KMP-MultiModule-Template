//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const COLLECTING: SettingDef = SettingDef {
    key: "web_analytics.collecting",
    label: "Count website visits",
    help: "Counts pages on the server, without cookies or visitor IDs. When off, nothing is counted.",
    kind: SettingKind::Toggle,
    default: "true",
    public: false,
};

/// Never less than the longest [`crate::shared::Period`], or its chart would
/// start with days that look quiet but were deleted.
pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "web_analytics.keep_days",
    label: "Keep website counts for (days)",
    help: "Older counts are deleted.",
    kind: SettingKind::Number { min: 90, max: 730 },
    default: "365",
    public: false,
};

pub const ALL: &[SettingDef] = &[COLLECTING, KEEP_DAYS];
