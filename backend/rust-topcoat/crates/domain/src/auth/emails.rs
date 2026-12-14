//! The text of every account email, in one place so wording stays consistent.
//!
//! Emails are plain text: nothing a user typed can inject HTML into them.

use app_core::config::SiteConfig;

use crate::shared::OutgoingEmail;

pub(crate) fn login_code(site: &SiteConfig, to: &str, code: &str, minutes: i64) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("{code} is your {} sign-in code", site.app_name),
        body: format!(
            "Your sign-in code for the {app} admin panel is:\n\n    {code}\n\n\
             It expires in {minutes} minutes and works once.\n\n\
             If you did not try to sign in, you can ignore this email.\n",
            app = site.app_name,
        ),
    }
}

pub(crate) fn password_reset(
    site: &SiteConfig,
    to: &str,
    token: &str,
    minutes: i64,
) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("Reset your {} admin password", site.app_name),
        body: format!(
            "Someone asked to reset the password for this email on the {app} admin panel.\n\n\
             Choose a new password here:\n{base}/auth/reset-password?token={token}\n\n\
             The link expires in {minutes} minutes and works once.\n\n\
             If it was not you, ignore this email: your password stays the same.\n",
            app = site.app_name,
            base = site.base_url,
        ),
    }
}

pub(crate) fn already_registered(site: &SiteConfig, to: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("Your {} admin account", site.app_name),
        body: format!(
            "Someone asked to create a {app} admin account with this email, \
             but an account already exists.\n\n\
             Forgot your password? Reset it here:\n{base}/auth/forgot-password\n\n\
             If it was not you, you can ignore this email.\n",
            app = site.app_name,
            base = site.base_url,
        ),
    }
}

pub(crate) fn account_approved(site: &SiteConfig, to: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("Your {} admin account is approved", site.app_name),
        body: format!(
            "Your account on the {app} admin panel has been approved.\n\n\
             Sign in here:\n{base}/auth/login\n",
            app = site.app_name,
            base = site.base_url,
        ),
    }
}

pub(crate) fn email_changed(site: &SiteConfig, old: &str, new: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: old.to_owned(),
        subject: format!("Your {} admin email was changed", site.app_name),
        body: format!(
            "The email of your {app} admin account was changed to {new}.\n\n\
             If you did not do this, contact another admin at once: someone \
             may be using your account.\n",
            app = site.app_name,
        ),
    }
}

pub(crate) fn password_changed(site: &SiteConfig, to: &str) -> OutgoingEmail {
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("Your {} admin password was changed", site.app_name),
        body: format!(
            "The password of your {app} admin account was changed, and your \
             other sessions were signed out.\n\n\
             If you did not do this, reset your password at once:\n\
             {base}/auth/forgot-password\n",
            app = site.app_name,
            base = site.base_url,
        ),
    }
}

pub(crate) fn two_factor_changed(site: &SiteConfig, to: &str, enabled: bool) -> OutgoingEmail {
    let (state, detail) = if enabled {
        (
            "on",
            "From now on, signing in also asks for a code from your authenticator app.",
        )
    } else {
        (
            "off",
            "Signing in no longer asks for a code from your authenticator app.",
        )
    };
    OutgoingEmail {
        to: to.to_owned(),
        subject: format!("{} admin: two-step sign-in is {state}", site.app_name),
        body: format!(
            "Two-step sign-in was turned {state} for your {app} admin account.\n\n\
             {detail}\n\n\
             If you did not do this, reset your password at once:\n\
             {base}/auth/forgot-password\n",
            app = site.app_name,
            base = site.base_url,
        ),
    }
}
