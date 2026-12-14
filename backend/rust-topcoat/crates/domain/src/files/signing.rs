//! Signed URLs for private files: `?expires=<unix seconds>&sig=<hmac>`.
//!
//! The signature is an HMAC-SHA256 of the key and the expiry with the server's
//! `FILES_SIGNING_KEY`, so a link cannot be altered or extended, and every
//! server with the same key accepts it. Changing the key invalidates every
//! link handed out.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct UrlSigner {
    key: Vec<u8>,
}

impl std::fmt::Debug for UrlSigner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UrlSigner(<redacted>)")
    }
}

impl UrlSigner {
    #[must_use]
    pub fn new(key: &[u8]) -> Self {
        Self { key: key.to_vec() }
    }

    fn mac(&self, file_key: &str, expires: i64) -> HmacSha256 {
        let mut mac = HmacSha256::new_from_slice(&self.key).expect("HMAC accepts any key length");
        mac.update(file_key.as_bytes());
        mac.update(b"\n");
        mac.update(expires.to_string().as_bytes());
        mac
    }

    #[must_use]
    pub fn sign(&self, file_key: &str, expires: DateTime<Utc>) -> String {
        URL_SAFE_NO_PAD.encode(
            self.mac(file_key, expires.timestamp())
                .finalize()
                .into_bytes(),
        )
    }

    /// Checks the signature in constant time, then the expiry.
    #[must_use]
    pub fn verify(
        &self,
        file_key: &str,
        expires: i64,
        signature: &str,
        now: DateTime<Utc>,
    ) -> bool {
        let Ok(signature) = URL_SAFE_NO_PAD.decode(signature) else {
            return false;
        };
        self.mac(file_key, expires).verify_slice(&signature).is_ok() && now.timestamp() < expires
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    #[test]
    fn signatures_bind_the_key_and_the_expiry() {
        let signer = UrlSigner::new(b"a key that is long enough for tests");
        let now = Utc::now();
        let expires = now + Duration::minutes(10);
        let sig = signer.sign("private/2026/12/a.pdf", expires);
        let at = expires.timestamp();

        assert!(signer.verify("private/2026/12/a.pdf", at, &sig, now));
        assert!(
            !signer.verify("private/2026/12/b.pdf", at, &sig, now),
            "other file"
        );
        assert!(
            !signer.verify("private/2026/12/a.pdf", at + 60, &sig, now),
            "extended"
        );
        assert!(
            !signer.verify("private/2026/12/a.pdf", at, &sig, expires),
            "expired"
        );
        assert!(!signer.verify("private/2026/12/a.pdf", at, "not base64!", now));
        let other = UrlSigner::new(b"another key");
        assert!(
            !other.verify("private/2026/12/a.pdf", at, &sig, now),
            "other server key"
        );
    }
}
