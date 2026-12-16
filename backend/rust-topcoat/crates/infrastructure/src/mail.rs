//! Outgoing email: SMTP in production, the log in UAT without an SMTP server.
//!
//! Both send in the background, so a request takes as long whether or not an
//! email goes out. That keeps response times from revealing which emails
//! belong to an account.

use app_core::{
    config::{AppEnv, MailConfig},
    error::{AppError, AppResult},
};
use app_domain::shared::{Mailer, OutgoingEmail};
use async_trait::async_trait;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    message::header::ContentType,
};
use std::sync::Arc;
use tracing::Instrument;

/// Builds the mailer for this environment.
pub fn mailer(config: &MailConfig, env: AppEnv) -> AppResult<Arc<dyn Mailer>> {
    match &config.smtp_url {
        Some(url) => Ok(Arc::new(SmtpMailer::new(url.expose(), &config.from)?)),
        None if env.is_prod() => Err(AppError::internal("SMTP_URL is required in PROD")),
        None => {
            tracing::warn!("SMTP_URL is not set: emails are written to the log (UAT only)");
            Ok(Arc::new(LogMailer))
        }
    }
}

pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl SmtpMailer {
    pub fn new(smtp_url: &str, from: &str) -> AppResult<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(smtp_url)
            .map_err(|_| AppError::internal("SMTP_URL is not a valid smtp:// or smtps:// URL"))?
            .build();
        let from = from
            .parse()
            .map_err(|_| AppError::internal("MAIL_FROM is not a valid address"))?;
        Ok(Self { transport, from })
    }

    fn message(&self, email: &OutgoingEmail) -> AppResult<Message> {
        let to: Mailbox = email
            .to
            .parse()
            .map_err(|_| AppError::field("email", "Enter a valid email address."))?;
        Message::builder()
            .from(self.from.clone())
            .to(to)
            .subject(&email.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(email.body.clone())
            .map_err(AppError::internal)
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, email: OutgoingEmail) -> AppResult<()> {
        let message = self.message(&email)?;
        let transport = self.transport.clone();
        // In the span of the request, so a failure shows its ID.
        let sending = async move {
            if let Err(error) = transport.send(message).await {
                // Not the subject: sign-in codes are in it, and admins can
                // read this in the server error log.
                tracing::error!(%error, "sending email failed");
            }
        };
        tokio::spawn(sending.in_current_span());
        Ok(())
    }
}

/// Writes emails to the log, codes and links included. UAT only: the
/// configuration refuses to start PROD without `SMTP_URL`.
#[derive(Debug, Default)]
pub struct LogMailer;

#[async_trait]
impl Mailer for LogMailer {
    async fn send(&self, email: OutgoingEmail) -> AppResult<()> {
        tracing::info!(
            to = %email.to,
            subject = %email.subject,
            "email (not sent, UAT log mailer)\n{}",
            email.body
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The pooled SMTP transport needs a Tokio runtime, as in the server.
    #[tokio::test]
    async fn builds_a_plain_text_message() {
        let mailer = SmtpMailer::new("smtp://localhost:2525", "Admin <no-reply@example.com>")
            .expect("valid settings");
        let message = mailer
            .message(&OutgoingEmail {
                to: "ada@example.com".into(),
                subject: "Hello".into(),
                body: "Body".into(),
            })
            .unwrap();
        let raw = String::from_utf8(message.formatted()).unwrap();
        assert!(raw.contains("To: ada@example.com"));
        assert!(raw.contains("Content-Type: text/plain"));
    }

    #[tokio::test]
    async fn prod_refuses_to_run_without_smtp() {
        let config = MailConfig {
            from: "no-reply@example.com".into(),
            smtp_url: None,
        };
        assert!(mailer(&config, AppEnv::Prod).is_err());
        assert!(mailer(&config, AppEnv::Uat).is_ok());
    }
}
