//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

/// The kill switch. Public, so the app reads it with remote config and
/// sends nothing while it is off.
pub const REPORTING: SettingDef = SettingDef {
    key: "app_errors.reporting",
    label: "Collect app errors",
    help: "When off, the app stops sending errors and the server stores none.",
    kind: SettingKind::Toggle,
    default: "true",
    public: true,
};

pub const ALERT_EMAIL: SettingDef = SettingDef {
    key: "app_errors.alert_email",
    label: "Send alerts to",
    help: "Gets the spike alerts and the daily summary. Leave empty to send none.",
    kind: SettingKind::Email,
    default: "",
    public: false,
};

pub const SPIKE_THRESHOLD: SettingDef = SettingDef {
    key: "app_errors.spike_threshold",
    label: "Errors per hour that count as a spike",
    help: "One error this often in an hour, and at least 3 times its usual rate, sends an alert. The same error alerts at most every 6 hours.",
    kind: SettingKind::Number {
        min: 1,
        max: 1_000_000,
    },
    default: "50",
    public: false,
};

pub const DAILY_SUMMARY: SettingDef = SettingDef {
    key: "app_errors.daily_summary",
    label: "Daily summary",
    help: "Emails the most frequent errors of the last 24 hours at 03:05 UTC. Days without errors send nothing.",
    kind: SettingKind::Toggle,
    default: "true",
    public: false,
};

pub const KEEP_DAYS: SettingDef = SettingDef {
    key: "app_errors.keep_days",
    label: "Keep errors for (days)",
    help: "Errors that did not happen again for this long are deleted.",
    kind: SettingKind::Number { min: 7, max: 365 },
    default: "30",
    public: false,
};

pub const ALL: &[SettingDef] = &[
    REPORTING,
    ALERT_EMAIL,
    SPIKE_THRESHOLD,
    DAILY_SUMMARY,
    KEEP_DAYS,
];
