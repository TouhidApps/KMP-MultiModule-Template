//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "backups.keep_days",
    label: "Keep backups for (days)",
    help: "Older ones are deleted after each new backup. The newest is always kept.",
    kind: SettingKind::Number { min: 1, max: 365 },
    default: "14",
    public: false,
};

pub const ALL: &[SettingDef] = &[KEEP_DAYS];
