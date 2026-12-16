//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

/// The kill switch. Public, so the app reads it with remote config and
/// sends nothing while it is off.
pub const COLLECTING: SettingDef = SettingDef {
    key: "app_analytics.collecting",
    label: "Collect app analytics",
    help: "When off, the app stops sending events and the server stores none.",
    kind: SettingKind::Toggle,
    default: "true",
    public: true,
};

/// Never less than the longest [`crate::shared::Period`], or its chart would end in
/// days that look quiet but were deleted.
pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "app_analytics.keep_days",
    label: "Keep analytics for (days)",
    help: "Older counts and active installs are deleted.",
    kind: SettingKind::Number { min: 90, max: 730 },
    default: "90",
    public: false,
};

pub const ALL: &[SettingDef] = &[COLLECTING, KEEP_DAYS];
