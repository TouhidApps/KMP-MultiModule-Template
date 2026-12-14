use sha2::{Digest, Sha256};

/// Generates secrets sent to users. Cryptographically random in production
/// (`app-infrastructure`), predictable in tests.
pub trait SecretGenerator: Send + Sync {
    /// A URL-safe random token with at least 256 bits of entropy.
    fn url_token(&self) -> String;

    /// A uniformly random numeric code with `digits` digits, e.g. `"042917"`.
    fn numeric_code(&self, digits: u32) -> String;
}

/// SHA-256 of `parts` joined with `:`. Used to store secrets without keeping them.
#[must_use]
pub fn sha256(parts: &[&str]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            hasher.update(b":");
        }
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

/// Compares two hashes in constant time, so timing does not leak how many
/// leading bytes of a guess were right.
#[must_use]
pub fn hashes_match(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0_u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::{hashes_match, sha256};

    #[test]
    fn compares_hashes() {
        assert!(hashes_match(&sha256(&["a"]), &sha256(&["a"])));
        assert!(!hashes_match(&sha256(&["a"]), &sha256(&["b"])));
    }

    #[test]
    fn hash_depends_on_every_part() {
        assert_ne!(sha256(&["a", "123456"]), sha256(&["b", "123456"]));
        assert_eq!(sha256(&["a", "1"]), sha256(&["a", "1"]));
    }
}
