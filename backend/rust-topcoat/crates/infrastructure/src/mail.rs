//! Outgoing email: SMTP in production, the log in UAT without an SMTP server.
//!
//! Both send in the background, so a request takes as long whether or not an
//! email goes out. That keeps response times from revealing which emails
//! belong to an account.

use app_core::{
    config::{AppEnv, MailConfig},
    error::{AppError, AppResult},
};
use app_domain::{
    outgoing_calls::{CallRecorder, Operation},
    shared::{Mailer, OutgoingEmail, ServiceCheck, ServiceState},
};
use async_trait::async_trait;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::Mailbox,
    message::header::ContentType,
};
use std::sync::Arc;
use tracing::Instrument;

use crate::outgoing::{Call, with_causes};

/// Builds the mailer for this environment.
pub fn mailer(
    config: &MailConfig,
    env: AppEnv,
    calls: &Arc<CallRecorder>,
) -> AppResult<Arc<dyn Mailer>> {
    match &config.smtp_url {
        Some(url) => Ok(Arc::new(SmtpMailer::new(
            url.expose(),
            &config.from,
            calls.clone(),
        )?)),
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
    calls: Arc<CallRecorder>,
}

impl SmtpMailer {
    pub fn new(smtp_url: &str, from: &str, calls: Arc<CallRecorder>) -> AppResult<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(smtp_url)
            .map_err(|_| AppError::internal("SMTP_URL is not a valid smtp:// or smtps:// URL"))?
            .build();
        let from = from
            .parse()
            .map_err(|_| AppError::internal("MAIL_FROM is not a valid address"))?;
        Ok(Self {
            transport,
            from,
            calls,
        })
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
impl ServiceCheck for SmtpMailer {
    /// Connects, signs in and says "nothing to do" (`NOOP`).
    async fn check(&self) -> ServiceState {
        match self.transport.test_connection().await {
            Ok(true) => ServiceState::Working("The email server accepts the sign-in.".to_owned()),
            Ok(false) => ServiceState::Failed("The email server closed the connection.".to_owned()),
            Err(error) => ServiceState::Failed(with_causes(&error)),
        }
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, email: OutgoingEmail) -> AppResult<()> {
        let message = self.message(&email)?;
        let transport = self.transport.clone();
        let calls = self.calls.clone();
        // In the span of the request, so a failure shows its ID.
        let sending = async move {
            let call = Call::start(&calls, Operation::EmailSend);
            let sent = transport.send(message).await;
            let code = match &sent {
                Ok(response) => Some(response.code()),
                Err(error) => error.status(),
            };
            call.finish(
                code.map(u16::from),
                sent.as_ref().err().map(|error| with_causes(error)),
            );
            if let Err(error) = sent {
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
impl ServiceCheck for LogMailer {
    async fn check(&self) -> ServiceState {
        ServiceState::Off("SMTP_URL is not set: emails are written to the log.".to_owned())
    }
}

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
        let mailer = SmtpMailer::new(
            "smtp://localhost:2525",
            "Admin <no-reply@example.com>",
            Arc::default(),
        )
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
    async fn a_failed_email_is_in_the_call_log() {
        // A port that was just free, so nothing listens on it.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port();
        let calls = Arc::new(CallRecorder::default());
        let url = format!("smtp://127.0.0.1:{port}");
        let mailer = SmtpMailer::new(&url, "no-reply@example.com", calls.clone()).unwrap();
        mailer
            .send(OutgoingEmail {
                to: "ada@example.com".into(),
                subject: "123456 is your code".into(),
                body: "Body".into(),
            })
            .await
            .unwrap();

        let mut noted = Vec::new();
        while noted.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            noted = calls.take().calls;
        }
        let error = noted[0].error.as_deref().unwrap();
        assert!(error.to_lowercase().contains("refused"), "{error}");
        assert!(!error.contains("123456"));
    }

    #[tokio::test]
    async fn the_check_tries_the_server_without_sending() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port();
        let url = format!("smtp://user:secret@127.0.0.1:{port}");
        let mailer = SmtpMailer::new(&url, "no-reply@example.com", Arc::default()).unwrap();
        let ServiceState::Failed(reason) = mailer.check().await else {
            panic!("nothing listens there");
        };
        assert!(reason.to_lowercase().contains("refused"), "{reason}");
        assert!(!reason.contains("secret"));
        assert!(matches!(LogMailer.check().await, ServiceState::Off(_)));
    }

    #[tokio::test]
    async fn prod_refuses_to_run_without_smtp() {
        let config = MailConfig {
            from: "no-reply@example.com".into(),
            smtp_url: None,
        };
        assert!(mailer(&config, AppEnv::Prod, &Arc::default()).is_err());
        assert!(mailer(&config, AppEnv::Uat, &Arc::default()).is_ok());
    }
}
