//! Settings of this feature ([`crate::settings`]).

use crate::settings::{SettingDef, SettingKind};

pub const CONTACT_FORM: SettingDef = SettingDef {
    key: "feedback.contact_form",
    label: "Contact form on the website",
    help: "Shows /contact and its links. Messages arrive under Support → Feedback.",
    kind: SettingKind::Toggle,
    default: "true",
    public: false,
};

pub const ALL: &[SettingDef] = &[CONTACT_FORM];
