//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "outgoing_calls.keep_days",
    label: "Keep calls for (days)",
    help: "Older calls and their counts are deleted.",
    kind: SettingKind::Number { min: 2, max: 90 },
    default: "14",
    public: false,
};

pub const ALL: &[SettingDef] = &[KEEP_DAYS];
