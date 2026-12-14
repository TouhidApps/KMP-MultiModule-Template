//! Cryptographically secure secrets from the operating system's generator.

use app_domain::shared::SecretGenerator;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

#[derive(Debug, Default, Clone, Copy)]
pub struct OsSecrets;

impl OsSecrets {
    fn random_bytes<const N: usize>() -> [u8; N] {
        let mut bytes = [0_u8; N];
        // The OS generator only fails when the system is broken; serving
        // predictable secrets would be worse than stopping.
        getrandom::fill(&mut bytes).expect("the OS random number generator failed");
        bytes
    }
}

impl SecretGenerator for OsSecrets {
    fn url_token(&self) -> String {
        URL_SAFE_NO_PAD.encode(Self::random_bytes::<32>())
    }

    fn numeric_code(&self, digits: u32) -> String {
        let modulus = 10_u32.pow(digits);
        // Rejection sampling: drop the top of the range that would make some
        // codes slightly more likely than others.
        let limit = u32::MAX - (u32::MAX % modulus);
        loop {
            let value = u32::from_le_bytes(Self::random_bytes::<4>());
            if value < limit {
                let width = usize::try_from(digits).expect("few digits");
                return format!("{:0width$}", value % modulus);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_url_safe_and_unique() {
        let (a, b) = (OsSecrets.url_token(), OsSecrets.url_token());
        assert_eq!(a.len(), 43, "32 bytes in unpadded base64");
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_ne!(a, b);
    }

    #[test]
    fn codes_have_exactly_the_requested_digits() {
        for _ in 0..200 {
            let code = OsSecrets.numeric_code(6);
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
        }
    }
}
