use app_core::error::AppResult;

/// Hashes and verifies passwords. Argon2id in production (`app-infrastructure`),
/// a fast fake in tests.
pub trait PasswordHasher: Send + Sync {
    fn hash(&self, password: &str) -> AppResult<String>;

    /// Returns `false` for a wrong password *and* for a malformed hash.
    fn verify(&self, password: &str, hash: &str) -> bool;
}
