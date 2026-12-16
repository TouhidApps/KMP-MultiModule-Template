use app_core::error::AppResult;
use async_trait::async_trait;

use super::ServiceCheck;

/// A plain-text email. Plain text avoids HTML injection from user input and
/// renders in every client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingEmail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

/// Sends email. SMTP in production, the log in UAT, a recorder in tests.
#[async_trait]
pub trait Mailer: ServiceCheck {
    async fn send(&self, email: OutgoingEmail) -> AppResult<()>;
}
