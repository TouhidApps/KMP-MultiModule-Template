//! The emails to app users. Admins can change the text (`crate::emails`);
//! the built-in one is here, in English and Bangla.

use crate::emails::{EmailAudience, EmailDef, EmailText, EmailValue};

/// Every email of this module, for [`crate::emails::catalog`].
pub const EMAILS: &[&EmailDef] = &[
    &SIGN_IN_CODE,
    &WELCOME,
    &ACCOUNT_DELETED,
    &PASSWORD_CHANGED,
    &EMAIL_CHANGED,
];

pub(crate) static SIGN_IN_CODE: EmailDef = EmailDef {
    key: "app.sign_in_code",
    label: "Sign-in code",
    description: "Someone signs in to the app with an emailed code, or confirms deleting their account.",
    audience: EmailAudience::AppUsers,
    optional: false,
    values: &[
        EmailValue {
            name: "code",
            description: "The 6-digit code",
            sample: "123456",
            required: true,
        },
        EmailValue {
            name: "minutes",
            description: "How many minutes it works",
            sample: "10",
            required: false,
        },
    ],
    texts: &[
        EmailText {
            locale: "en",
            subject: "{{code}} is your {{app_name}} code",
            body: "Your code for the {{app_name}} app is:\n\n    {{code}}\n\n\
                   It expires in {{minutes}} minutes and works once.\n\n\
                   If you did not ask for it, you can ignore this email.",
        },
        EmailText {
            locale: "bn",
            subject: "আপনার {{app_name}} কোড {{code}}",
            body: "{{app_name}} অ্যাপের জন্য আপনার কোড:\n\n    {{code}}\n\n\
                   কোডটি {{minutes}} মিনিট পর্যন্ত কাজ করবে এবং একবারই ব্যবহার করা যাবে।\n\n\
                   আপনি কোডটি না চেয়ে থাকলে এই ইমেইল উপেক্ষা করুন।",
        },
    ],
};

/// Shows nothing the new user typed (their name): anyone can register with
/// someone else's email, and must not be able to write them a message.
pub(crate) static WELCOME: EmailDef = EmailDef {
    key: "app.welcome",
    label: "Welcome",
    description: "A new app account is created.",
    audience: EmailAudience::AppUsers,
    optional: true,
    values: &[],
    texts: &[
        EmailText {
            locale: "en",
            subject: "Welcome to {{app_name}}",
            body: "Your {{app_name}} account is ready.\n\n\
                   Sign in with this email on any phone to find your account there.\n\n\
                   If you did not create this account, reply to this email.",
        },
        EmailText {
            locale: "bn",
            subject: "{{app_name}}-এ স্বাগতম",
            body: "আপনার {{app_name}} অ্যাকাউন্ট তৈরি হয়েছে।\n\n\
                   যেকোনো ফোনে এই ইমেইল দিয়ে সাইন ইন করলে আপনার অ্যাকাউন্ট পাবেন।\n\n\
                   আপনি অ্যাকাউন্টটি না খুলে থাকলে এই ইমেইলের উত্তর দিন।",
        },
    ],
};

pub(crate) static ACCOUNT_DELETED: EmailDef = EmailDef {
    key: "app.account_deleted",
    label: "Account deleted",
    description: "A user deletes their account in the app.",
    audience: EmailAudience::AppUsers,
    optional: false,
    values: &[],
    texts: &[
        EmailText {
            locale: "en",
            subject: "Your {{app_name}} account was deleted",
            body: "Your {{app_name}} account and its data were deleted, as you asked in the app.\n\n\
                   You can create a new account at any time with the same email.\n\n\
                   If you did not do this, reply to this email.",
        },
        EmailText {
            locale: "bn",
            subject: "আপনার {{app_name}} অ্যাকাউন্ট মুছে ফেলা হয়েছে",
            body: "অ্যাপে আপনার অনুরোধ অনুযায়ী আপনার {{app_name}} অ্যাকাউন্ট ও এর তথ্য মুছে ফেলা হয়েছে।\n\n\
                   একই ইমেইল দিয়ে যেকোনো সময় নতুন অ্যাকাউন্ট খুলতে পারবেন।\n\n\
                   আপনি এটি না করে থাকলে এই ইমেইলের উত্তর দিন।",
        },
    ],
};

/// Sent after the password changes, so a stolen session can't change it quietly.
pub(crate) static PASSWORD_CHANGED: EmailDef = EmailDef {
    key: "app.password_changed",
    label: "Password changed",
    description: "A user sets or changes their password in the app.",
    audience: EmailAudience::AppUsers,
    optional: false,
    values: &[],
    texts: &[
        EmailText {
            locale: "en",
            subject: "Your {{app_name}} password was changed",
            body: "The password of your {{app_name}} account was just changed in the app. \
                   Other phones were signed out.\n\n\
                   If you did not do this, sign in with an emailed code and change it again, \
                   then reply to this email.",
        },
        EmailText {
            locale: "bn",
            subject: "আপনার {{app_name}} পাসওয়ার্ড বদলানো হয়েছে",
            body: "অ্যাপে এইমাত্র আপনার {{app_name}} অ্যাকাউন্টের পাসওয়ার্ড বদলানো হয়েছে। \
                   অন্য ফোনগুলো থেকে সাইন আউট করা হয়েছে।\n\n\
                   আপনি এটি না করে থাকলে ইমেইলে পাওয়া কোড দিয়ে সাইন ইন করে আবার পাসওয়ার্ড বদলান, \
                   তারপর এই ইমেইলের উত্তর দিন।",
        },
    ],
};

/// Sent to the **old** address after the email changes. It names no new
/// address, so it leaks nothing to whoever reads the old inbox.
pub(crate) static EMAIL_CHANGED: EmailDef = EmailDef {
    key: "app.email_changed",
    label: "Email changed",
    description: "A user moves their account to another email in the app (sent to the old one).",
    audience: EmailAudience::AppUsers,
    optional: false,
    values: &[],
    texts: &[
        EmailText {
            locale: "en",
            subject: "Your {{app_name}} account moved to another email",
            body: "Your {{app_name}} account now signs in with another email address, \
                   as asked in the app. This address is no longer linked to it.\n\n\
                   If you did not do this, reply to this email.",
        },
        EmailText {
            locale: "bn",
            subject: "আপনার {{app_name}} অ্যাকাউন্ট অন্য ইমেইলে সরানো হয়েছে",
            body: "অ্যাপে অনুরোধ অনুযায়ী আপনার {{app_name}} অ্যাকাউন্ট এখন অন্য একটি ইমেইল দিয়ে সাইন ইন করে। \
                   এই ঠিকানাটি আর এর সাথে যুক্ত নেই।\n\n\
                   আপনি এটি না করে থাকলে এই ইমেইলের উত্তর দিন।",
        },
    ],
};
