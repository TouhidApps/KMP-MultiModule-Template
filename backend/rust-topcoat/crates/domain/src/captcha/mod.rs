//! A check that a person, not a script, fills in a public form: signing in,
//! registering, the contact form and others that robots like.
//!
//! The forms only know [`Captcha`]. The template ships one, [`SumCaptcha`]:
//! a small sum drawn as a picture, with no outside service, cookie or script.
//! To use another one, such as ALTCHA, implement the trait, add its
//! [`Challenge`] and draw that in `captcha_field` of the web crate. No form
//! changes.
//!
//! See `docs/features/captcha.md`.

mod sum;

use app_core::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

pub use sum::{Sum, SumCaptcha, SumChallenge, TTL_MINUTES};

/// One kind of captcha. Which one is used is decided in one place, where the
/// web crate builds its state.
#[async_trait]
pub trait Captcha: Send + Sync {
    /// Something new to solve, for one form.
    fn new_challenge(&self) -> Challenge;

    /// Whether the form was solved. `token` and `answer` are the form's
    /// fields `captcha_token` and `captcha`, as sent: they can be anything,
    /// or empty. A solved challenge must not work twice ([`UsedCaptchas`]).
    async fn check(&self, token: &str, answer: &str) -> AppResult<bool>;
}

/// What a form shows. One variant per kind, so a new kind does not compile
/// until the form field can draw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Challenge {
    Sum(SumChallenge),
}

/// The `used_captchas` table, for every kind that has to work only once.
#[async_trait]
pub trait UsedCaptchas: Send + Sync {
    /// Marks a challenge as used; `false` when it was already. Also forgets
    /// those that expired before `now`.
    async fn use_once(
        &self,
        id: Uuid,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> AppResult<bool>;
}
