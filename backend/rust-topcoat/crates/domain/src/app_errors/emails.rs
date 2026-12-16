//! The alert emails. Their lists name errors by class and tag only
//! ([`super::ErrorGroup::email_line`]): anyone can send the endpoint a
//! message, and must not be able to write to the team with it.

use crate::emails::{EmailAudience, EmailDef, EmailText, EmailValue};

/// Every email of this module, for [`crate::emails::catalog`].
pub const EMAILS: &[&EmailDef] = &[&SPIKE, &DAILY_SUMMARY];

const LINK: EmailValue = EmailValue {
    name: "link",
    description: "The App errors page of the admin panel",
    sample: "https://example.com/admin/app-errors",
    required: true,
};

const ERRORS: EmailValue = EmailValue {
    name: "errors",
    description: "One line per error, most frequent first",
    sample: "- SerializationException (profile/data): 120 times",
    required: true,
};

pub(crate) static SPIKE: EmailDef = EmailDef {
    key: "app_errors.spike",
    label: "App error spike",
    description: "An app error suddenly happens often. Sent to the address in Settings → App errors.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[ERRORS, LINK],
    texts: &[EmailText {
        locale: "en",
        subject: "{{app_name}}: app errors are spiking",
        body: "These errors happened unusually often in the last hour:\n\n{{errors}}\n\n\
               See them in the admin panel:\n{{link}}",
    }],
};

pub(crate) static DAILY_SUMMARY: EmailDef = EmailDef {
    key: "app_errors.daily_summary",
    label: "App errors, daily summary",
    description: "Every day with app errors. Sent to the address in Settings → App errors.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[
        EmailValue {
            name: "total",
            description: "All errors of the last 24 hours",
            sample: "182",
            required: false,
        },
        EmailValue {
            name: "new",
            description: "Errors seen for the first time",
            sample: "3",
            required: false,
        },
        ERRORS,
        LINK,
    ],
    texts: &[EmailText {
        locale: "en",
        subject: "{{app_name}}: {{total}} app errors in the last 24 hours",
        body: "Errors in the last 24 hours: {{total}}\nSeen for the first time: {{new}}\n\n\
               Most frequent:\n\n{{errors}}\n\nSee them in the admin panel:\n{{link}}",
    }],
};
