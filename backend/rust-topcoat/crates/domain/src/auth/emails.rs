//! The emails to admins. Admins can change the text (`crate::emails`); the
//! built-in one is here. English only: so is the admin panel.

use crate::emails::{EmailAudience, EmailDef, EmailText, EmailValue};

/// Every email of this module, for [`crate::emails::catalog`].
pub const EMAILS: &[&EmailDef] = &[
    &LOGIN_CODE,
    &PASSWORD_RESET,
    &ALREADY_REGISTERED,
    &ACCOUNT_APPROVED,
    &EMAIL_CHANGED,
    &PASSWORD_CHANGED,
    &TWO_FACTOR_ON,
    &TWO_FACTOR_OFF,
];

const MINUTES: EmailValue = EmailValue {
    name: "minutes",
    description: "How many minutes it works",
    sample: "10",
    required: false,
};

pub(crate) static LOGIN_CODE: EmailDef = EmailDef {
    key: "admin.sign_in_code",
    label: "Sign-in code",
    description: "An admin signs in with an emailed code.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[
        EmailValue {
            name: "code",
            description: "The 6-digit code",
            sample: "123456",
            required: true,
        },
        MINUTES,
    ],
    texts: &[EmailText {
        locale: "en",
        subject: "{{code}} is your {{app_name}} sign-in code",
        body: "Your sign-in code for the {{app_name}} admin panel is:\n\n    {{code}}\n\n\
               It expires in {{minutes}} minutes and works once.\n\n\
               If you did not try to sign in, you can ignore this email.",
    }],
};

pub(crate) static PASSWORD_RESET: EmailDef = EmailDef {
    key: "admin.password_reset",
    label: "Password reset",
    description: "An admin asks for a new password on the sign-in page.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[
        EmailValue {
            name: "link",
            description: "The link to choose a new password",
            sample: "https://example.com/auth/reset-password?token=sample",
            required: true,
        },
        MINUTES,
    ],
    texts: &[EmailText {
        locale: "en",
        subject: "Reset your {{app_name}} admin password",
        body: "Someone asked to reset the password for this email on the {{app_name}} admin panel.\n\n\
               Choose a new password here:\n{{link}}\n\n\
               The link expires in {{minutes}} minutes and works once.\n\n\
               If it was not you, ignore this email: your password stays the same.",
    }],
};

pub(crate) static ALREADY_REGISTERED: EmailDef = EmailDef {
    key: "admin.already_registered",
    label: "Account already exists",
    description: "Someone registers as an admin with an email that has an account.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[],
    texts: &[EmailText {
        locale: "en",
        subject: "Your {{app_name}} admin account",
        body: "Someone asked to create a {{app_name}} admin account with this email, \
               but an account already exists.\n\n\
               Forgot your password? Reset it here:\n{{site_url}}/auth/forgot-password\n\n\
               If it was not you, you can ignore this email.",
    }],
};

pub(crate) static ACCOUNT_APPROVED: EmailDef = EmailDef {
    key: "admin.approved",
    label: "Account approved",
    description: "A new admin's registration is approved.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[],
    texts: &[EmailText {
        locale: "en",
        subject: "Your {{app_name}} admin account is approved",
        body: "Your account on the {{app_name}} admin panel has been approved.\n\n\
               Sign in here:\n{{site_url}}/auth/login",
    }],
};

pub(crate) static EMAIL_CHANGED: EmailDef = EmailDef {
    key: "admin.email_changed",
    label: "Email changed",
    description: "An admin changes their email. Sent to the old one.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[EmailValue {
        name: "new_email",
        description: "The new email",
        sample: "new@example.com",
        required: true,
    }],
    texts: &[EmailText {
        locale: "en",
        subject: "Your {{app_name}} admin email was changed",
        body: "The email of your {{app_name}} admin account was changed to {{new_email}}.\n\n\
               If you did not do this, contact another admin at once: someone \
               may be using your account.",
    }],
};

pub(crate) static PASSWORD_CHANGED: EmailDef = EmailDef {
    key: "admin.password_changed",
    label: "Password changed",
    description: "An admin changes their password.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[],
    texts: &[EmailText {
        locale: "en",
        subject: "Your {{app_name}} admin password was changed",
        body: "The password of your {{app_name}} admin account was changed, and your \
               other sessions were signed out.\n\n\
               If you did not do this, reset your password at once:\n\
               {{site_url}}/auth/forgot-password",
    }],
};

pub(crate) static TWO_FACTOR_ON: EmailDef = EmailDef {
    key: "admin.two_factor_on",
    label: "Two-step sign-in turned on",
    description: "An admin turns on two-step sign-in.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[],
    texts: &[EmailText {
        locale: "en",
        subject: "{{app_name}} admin: two-step sign-in is on",
        body: "Two-step sign-in was turned on for your {{app_name}} admin account.\n\n\
               From now on, signing in also asks for a code from your authenticator app.\n\n\
               If you did not do this, reset your password at once:\n\
               {{site_url}}/auth/forgot-password",
    }],
};

pub(crate) static TWO_FACTOR_OFF: EmailDef = EmailDef {
    key: "admin.two_factor_off",
    label: "Two-step sign-in turned off",
    description: "An admin turns off two-step sign-in.",
    audience: EmailAudience::Admins,
    optional: false,
    values: &[],
    texts: &[EmailText {
        locale: "en",
        subject: "{{app_name}} admin: two-step sign-in is off",
        body: "Two-step sign-in was turned off for your {{app_name}} admin account.\n\n\
               Signing in no longer asks for a code from your authenticator app.\n\n\
               If you did not do this, reset your password at once:\n\
               {{site_url}}/auth/forgot-password",
    }],
};
