//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "server_errors.keep_days",
    label: "Keep errors for (days)",
    help: "Errors that did not happen again for this long are deleted.",
    kind: SettingKind::Number { min: 7, max: 365 },
    default: "30",
    public: false,
};

pub const ALL: &[SettingDef] = &[KEEP_DAYS];
