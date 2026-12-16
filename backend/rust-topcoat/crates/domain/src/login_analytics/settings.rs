//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "login_analytics.keep_days",
    label: "Keep sign-in tries for (days)",
    help: "Older ones are deleted. They hold IP addresses, which are personal data.",
    kind: SettingKind::Number { min: 7, max: 365 },
    default: "90",
    public: false,
};

pub const ALL: &[SettingDef] = &[KEEP_DAYS];
