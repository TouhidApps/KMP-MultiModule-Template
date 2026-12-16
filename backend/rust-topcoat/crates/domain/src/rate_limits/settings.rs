//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const BLOCKING: SettingDef = SettingDef {
    key: "rate_limits.blocking",
    label: "Refuse calls over the limits",
    help: "Off: calls are still counted, but none is refused.",
    kind: SettingKind::Toggle,
    default: "true",
    public: false,
};

pub const PER_ADDRESS: SettingDef = SettingDef {
    key: "rate_limits.per_address",
    label: "Calls a minute from one IP address",
    help: "Keep this high: everyone on a mobile network or in an office can share one address.",
    kind: SettingKind::Number {
        min: 30,
        max: 100_000,
    },
    default: "600",
    public: false,
};

pub const PER_INSTALL: SettingDef = SettingDef {
    key: "rate_limits.per_install",
    label: "Calls a minute from one install",
    help: "For calls with the X-Installation-Id header.",
    kind: SettingKind::Number {
        min: 10,
        max: 100_000,
    },
    default: "120",
    public: false,
};

pub const PER_USER: SettingDef = SettingDef {
    key: "rate_limits.per_user",
    label: "Calls a minute from one signed-in user",
    help: "All devices of the user together.",
    kind: SettingKind::Number {
        min: 10,
        max: 100_000,
    },
    default: "240",
    public: false,
};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "rate_limits.keep_days",
    label: "Keep callers for (days)",
    help: "They include IP addresses. Older ones and the counts are deleted.",
    kind: SettingKind::Number { min: 7, max: 90 },
    default: "30",
    public: false,
};

pub const ALL: &[SettingDef] = &[BLOCKING, PER_ADDRESS, PER_INSTALL, PER_USER, KEEP_DAYS];
