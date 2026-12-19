//! Time-based one-time passwords (RFC 6238), as used by authenticator apps
//! (Google Authenticator, Microsoft Authenticator, 1Password, Aegis…):
//! HMAC-SHA1, 6 digits, 30-second steps, base32 secrets.

use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha1::Sha1;

/// Seconds per code.
pub const STEP_SECONDS: i64 = 30;
/// Codes from one step before or after are accepted, for clock drift.
const DRIFT_STEPS: i64 = 1;
const DIGITS: u32 = 6;
/// 160 bits, as RFC 4226 recommends.
pub const SECRET_BYTES: usize = 20;

/// The time step `at` falls in.
#[must_use]
pub fn step_at(at: DateTime<Utc>) -> i64 {
    at.timestamp().div_euclid(STEP_SECONDS)
}

/// The code for `step` (RFC 4226 HOTP with the step as counter).
#[must_use]
pub fn code_at_step(secret: &[u8], step: i64) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).expect("HMAC takes any key length");
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[19] & 0x0f);
    let binary = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    format!(
        "{:0width$}",
        binary % 10_u32.pow(DIGITS),
        width = DIGITS as usize
    )
}

/// The step whose code is `code`, near `now` and after `last_used_step`
/// (a code works once). `None` when it matches no allowed step.
#[must_use]
pub fn matching_step(
    secret: &[u8],
    code: &str,
    now: DateTime<Utc>,
    last_used_step: Option<i64>,
) -> Option<i64> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if code.len() != DIGITS as usize {
        return None;
    }
    let current = step_at(now);
    (current - DRIFT_STEPS..=current + DRIFT_STEPS)
        .filter(|step| last_used_step.is_none_or(|used| *step > used))
        .find(|step| constant_time_eq(code_at_step(secret, *step).as_bytes(), code.as_bytes()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// RFC 4648 base32 without padding: what authenticator apps expect.
#[must_use]
pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(BASE32[((buffer >> bits) & 31) as usize]));
        }
    }
    if bits > 0 {
        out.push(char::from(BASE32[((buffer << (5 - bits)) & 31) as usize]));
    }
    out
}

/// The URI an authenticator app reads from the QR code.
#[must_use]
pub fn otpauth_uri(issuer: &str, account: &str, secret: &[u8]) -> String {
    let issuer_part = percent_encode(issuer);
    format!(
        "otpauth://totp/{issuer_part}:{account}?secret={secret}&issuer={issuer_part}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}",
        account = percent_encode(account),
        secret = base32_encode(secret),
    )
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~@".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238 appendix B, SHA-1 secret.
    const RFC_SECRET: &[u8] = b"12345678901234567890";

    fn at(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(seconds, 0).unwrap()
    }

    #[test]
    fn codes_match_the_rfc_test_vectors() {
        // The RFC lists 8 digits; the last 6 are the 6-digit code.
        for (seconds, expected) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(code_at_step(RFC_SECRET, step_at(at(seconds))), expected);
        }
    }

    #[test]
    fn codes_work_within_one_step_and_only_once() {
        let now = at(1_234_567_890);
        let step = step_at(now);
        let code = code_at_step(RFC_SECRET, step);
        let previous = code_at_step(RFC_SECRET, step - 1);
        let too_old = code_at_step(RFC_SECRET, step - 2);

        assert_eq!(matching_step(RFC_SECRET, &code, now, None), Some(step));
        assert_eq!(
            matching_step(RFC_SECRET, "005 924", now, None),
            Some(step),
            "spaces are ignored"
        );
        assert_eq!(
            matching_step(RFC_SECRET, &previous, now, None),
            Some(step - 1)
        );
        assert_eq!(matching_step(RFC_SECRET, &too_old, now, None), None);
        assert_eq!(
            matching_step(RFC_SECRET, &code, now, Some(step)),
            None,
            "replay"
        );
        assert_eq!(matching_step(RFC_SECRET, "12345", now, None), None);
    }

    #[test]
    fn secrets_encode_as_base32_for_authenticator_apps() {
        assert_eq!(base32_encode(b""), "");
        assert_eq!(base32_encode(b"f"), "MY");
        assert_eq!(base32_encode(b"foobar"), "MZXW6YTBOI");
        assert_eq!(
            base32_encode(RFC_SECRET),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(
            otpauth_uri("Example", "ada@example.com", b"foobar"),
            "otpauth://totp/Example:ada@example.com?secret=MZXW6YTBOI&issuer=Example&algorithm=SHA1&digits=6&period=30"
        );
        assert!(otpauth_uri("My App", "a@b.c", b"x").starts_with("otpauth://totp/My%20App:"));
    }
}
