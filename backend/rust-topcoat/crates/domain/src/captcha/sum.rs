//! A small sum, drawn as a picture.
//!
//! - The numbers come from the token and the server's secret key, so the
//!   token does not give them away and nothing is stored when a form opens.
//! - A sum works for [`TTL_MINUTES`] and once, right or wrong: the next try
//!   needs a new one. Only used ones are stored, until they expire.
//!
//! It stops simple scripts. A program that reads pictures can solve it, so
//! the limits per email and address stay just as needed.

use std::sync::Arc;

use app_core::{clock::Clock, error::AppResult};
use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

use super::{Captcha, Challenge, UsedCaptchas};

/// Long enough to fill in the longest form.
pub const TTL_MINUTES: i64 = 20;

/// `left + right`, or `left - right` that is never below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sum {
    pub left: u8,
    pub right: u8,
    pub minus: bool,
}

impl Sum {
    fn from_random(bytes: &[u8]) -> Self {
        let (a, b) = (bytes[0] % 9 + 1, bytes[1] % 9 + 1);
        let minus = bytes[2] % 2 == 1;
        // The larger one first, or the answer may be negative.
        let (left, right) = if minus { (a.max(b), a.min(b)) } else { (a, b) };
        Self { left, right, minus }
    }

    #[must_use]
    pub fn answer(self) -> u8 {
        if self.minus {
            self.left - self.right
        } else {
            self.left + self.right
        }
    }

    /// `4+3=?`, as it is drawn.
    #[must_use]
    pub fn text(self) -> String {
        let sign = if self.minus { '-' } else { '+' };
        format!("{}{sign}{}=?", self.left, self.right)
    }
}

/// A new sum for one form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SumChallenge {
    /// Sent back with the answer.
    pub token: String,
    /// For the picture only: never write it into the page.
    pub sum: Sum,
}

pub struct SumCaptcha {
    key: Vec<u8>,
    used: Arc<dyn UsedCaptchas>,
    clock: Arc<dyn Clock>,
}

impl SumCaptcha {
    /// `key` is a server secret; other uses of the same key don't clash.
    #[must_use]
    pub fn new(key: &[u8], used: Arc<dyn UsedCaptchas>, clock: Arc<dyn Clock>) -> Self {
        Self {
            key: key.to_vec(),
            used,
            clock,
        }
    }

    #[must_use]
    pub fn new_sum(&self) -> SumChallenge {
        let id = Uuid::new_v4();
        let expires = (self.clock.now() + Duration::minutes(TTL_MINUTES)).timestamp();
        let signature =
            URL_SAFE_NO_PAD.encode(self.mac("token", id, expires).finalize().into_bytes());
        SumChallenge {
            token: format!("{}.{expires}.{signature}", id.simple()),
            sum: self.sum(id, expires),
        }
    }

    /// What solves `token`, for tests of the forms.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn solve(&self, token: &str) -> u8 {
        let (id, expires_at) = self.read(token).expect("a real token");
        self.sum(id, expires_at.timestamp()).answer()
    }

    /// The parts of a token this server signed.
    fn read(&self, token: &str) -> Option<(Uuid, DateTime<Utc>)> {
        let mut parts = token.splitn(3, '.');
        let id = Uuid::parse_str(parts.next()?).ok()?;
        let expires: i64 = parts.next()?.parse().ok()?;
        let signature = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
        self.mac("token", id, expires)
            .verify_slice(&signature)
            .ok()?;
        Some((id, DateTime::from_timestamp(expires, 0)?))
    }

    fn sum(&self, id: Uuid, expires: i64) -> Sum {
        Sum::from_random(&self.mac("sum", id, expires).finalize().into_bytes())
    }

    fn mac(&self, purpose: &str, id: Uuid, expires: i64) -> Hmac<Sha256> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.key).expect("HMAC accepts any key length");
        mac.update(format!("captcha\n{purpose}\n{id}\n{expires}").as_bytes());
        mac
    }
}

#[async_trait]
impl Captcha for SumCaptcha {
    fn new_challenge(&self) -> Challenge {
        Challenge::Sum(self.new_sum())
    }

    /// A real token is used up by this, whatever the answer.
    async fn check(&self, token: &str, answer: &str) -> AppResult<bool> {
        let now = self.clock.now();
        let Some((id, expires_at)) = self.read(token) else {
            return Ok(false);
        };
        if expires_at <= now || !self.used.use_once(id, expires_at, now).await? {
            return Ok(false);
        }
        let expected = self.sum(id, expires_at.timestamp()).answer();
        Ok(number(answer) == Some(u32::from(expected)))
    }
}

/// A typed number, in Western or Bangla digits.
fn number(text: &str) -> Option<u32> {
    let digits: String = text
        .trim()
        .chars()
        .map(|c| match c {
            '০'..='৯' => char::from_digit(u32::from(c) - u32::from('০'), 10).unwrap_or(c),
            other => other,
        })
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::testing::InMemory;

    #[tokio::test]
    async fn the_right_answer_works_once() {
        let captcha = InMemory::new().captcha_service();
        let challenge = captcha.new_sum();
        let answer = format!(" {} ", challenge.sum.answer());

        assert!(captcha.check(&challenge.token, &answer).await.unwrap());
        assert!(!captcha.check(&challenge.token, &answer).await.unwrap());
    }

    #[tokio::test]
    async fn a_wrong_answer_uses_it_up() {
        let captcha = InMemory::new().captcha_service();
        for wrong in ["", "99", "-1", "seven"] {
            let challenge = captcha.new_sum();
            let answer = challenge.sum.answer().to_string();
            assert!(!captcha.check(&challenge.token, wrong).await.unwrap());
            assert!(!captcha.check(&challenge.token, &answer).await.unwrap());
        }
    }

    #[tokio::test]
    async fn late_and_made_up_tokens_fail() {
        let fakes = InMemory::new();
        let captcha = fakes.captcha_service();
        let challenge = captcha.new_sum();
        let answer = challenge.sum.answer().to_string();

        let extended = challenge.token.replacen(".1", ".2", 1);
        for token in ["", "a.b.c", extended.as_str(), &challenge.token[..40]] {
            assert!(!captcha.check(token, &answer).await.unwrap(), "{token}");
        }
        fakes.clock.advance(Duration::minutes(TTL_MINUTES));
        assert!(!captcha.check(&challenge.token, &answer).await.unwrap());
    }

    #[test]
    fn sums_differ_and_stay_easy() {
        let captcha = InMemory::new().captcha_service();
        let texts: HashSet<String> = (0..500)
            .map(|_| {
                let sum = captcha.new_sum().sum;
                assert!(sum.answer() <= 18 && (1..=9).contains(&sum.left));
                assert_eq!(sum.text().len(), 5);
                sum.text()
            })
            .collect();
        assert!(texts.len() > 50, "only {}", texts.len());
    }

    #[test]
    fn bangla_digits_count() {
        assert_eq!(number(" ১৭ "), Some(17));
        assert_eq!(number("7"), Some(7));
        assert_eq!(number("7a"), None);
    }
}
