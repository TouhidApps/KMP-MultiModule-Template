//! Emails to app users. Plain text, like the admin emails.

use app_core::config::SiteConfig;

use super::model::CODE_MINUTES;
use crate::shared::OutgoingEmail;

pub(crate) fn sign_in_code(site: &SiteConfig, to: &str, code: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("{code} is your {} code", site.app_name),
        body: format!(
            "Your code for the {app} app is:\n\n    {code}\n\n\
             It expires in {CODE_MINUTES} minutes and works once.\n\n\
             If you did not ask for it, you can ignore this email.\n",
            app = site.app_name,
        ),
    }
}

pub(crate) fn account_deleted(site: &SiteConfig, to: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("Your {} account was deleted", site.app_name),
        body: format!(
            "Your {app} account and its data were deleted, as you asked in the app.\n\n\
             You can create a new account at any time with the same email.\n\n\
             If you did not do this, reply to this email.\n",
            app = site.app_name,
        ),
    }
}
