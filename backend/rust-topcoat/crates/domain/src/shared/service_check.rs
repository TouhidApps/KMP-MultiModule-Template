use async_trait::async_trait;

/// What trying another service showed. The text is for admins: never a
/// password, a token or an address of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceState {
    /// It answered; the text says what was reached.
    Working(String),
    /// Not set up on this server; the text says what happens instead.
    Off(String),
    /// It is set up and does not work; the text says why.
    Failed(String),
}

/// Tries a service for real, without anything a person would notice: no
/// email, no push. May take seconds.
#[async_trait]
pub trait ServiceCheck: Send + Sync {
    async fn check(&self) -> ServiceState;
}
