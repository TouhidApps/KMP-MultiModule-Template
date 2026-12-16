//! Push delivery through Firebase Cloud Messaging (HTTP v1).
//!
//! The server signs in as the Firebase project's service account: it signs a
//! short JWT with the account's private key (RS256), trades it at Google's
//! token endpoint for an access token (cached for its lifetime, about an
//! hour), and posts one message per device to
//! `/v1/projects/<project>/messages:send`.
//!
//! - Android gets **data-only, high-priority** messages, so the app builds
//!   the notification itself in every state (see the push skill).
//! - iOS gets an APNs alert with the same data, because the app's code does
//!   not run when an alert arrives.
//!
//! Each environment has its own Firebase project and its own credentials
//! file (`FCM_CREDENTIALS_FILE`), so a UAT server can never reach PROD
//! devices: their tokens belong to another project and FCM refuses them.

use std::time::{Duration, Instant};

use std::sync::Arc;

use app_core::{
    config::AppEnv,
    error::{AppError, AppResult},
};
use app_domain::{
    app_status::Platform,
    outgoing_calls::{CallRecorder, Operation},
    push::{OutgoingPush, PushSender, SendResult, SenderMode},
    shared::{ServiceCheck, ServiceState},
};
use async_trait::async_trait;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::outgoing::{Call, with_causes};

const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const FCM_BASE_URL: &str = "https://fcm.googleapis.com";
const TIMEOUT: Duration = Duration::from_secs(15);
/// Refresh this long before the access token expires.
const EARLY_REFRESH: Duration = Duration::from_secs(120);
/// How long an undelivered message waits on FCM (the device is offline).
const TTL: &str = "86400s";

/// The fields of a service account JSON key the sender needs.
#[derive(Deserialize)]
struct ServiceAccount {
    project_id: String,
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

fn default_token_uri() -> String {
    "https://oauth2.googleapis.com/token".to_owned()
}

/// Google's answer to the sign-in.
#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

struct AccessToken {
    value: String,
    expires: Instant,
}

pub struct FcmSender {
    client: reqwest::Client,
    project_id: String,
    client_email: String,
    key: EncodingKey,
    token_uri: String,
    base_url: String,
    token: Mutex<Option<AccessToken>>,
    calls: Arc<CallRecorder>,
}

impl FcmSender {
    /// Reads a service account key file (Firebase console → Project
    /// settings → Service accounts → Generate new private key).
    pub fn from_file(path: &str, calls: Arc<CallRecorder>) -> AppResult<Self> {
        let json = std::fs::read_to_string(path).map_err(|error| {
            AppError::internal(format!("reading FCM_CREDENTIALS_FILE: {error}"))
        })?;
        Self::from_json(&json, FCM_BASE_URL, calls)
    }

    /// From the key's JSON; `base_url` is FCM's address (a test server in
    /// tests).
    pub fn from_json(json: &str, base_url: &str, calls: Arc<CallRecorder>) -> AppResult<Self> {
        let account: ServiceAccount = serde_json::from_str(json).map_err(|error| {
            AppError::internal(format!(
                "FCM_CREDENTIALS_FILE is not a service account key: {error}"
            ))
        })?;
        let key = EncodingKey::from_rsa_pem(account.private_key.as_bytes())
            .map_err(|error| AppError::internal(format!("FCM private key: {error}")))?;
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(AppError::internal)?;
        Ok(Self {
            client,
            project_id: account.project_id,
            client_email: account.client_email,
            key,
            token_uri: account.token_uri,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token: Mutex::new(None),
            calls,
        })
    }

    /// A valid access token, from the cache or a new sign-in.
    async fn access_token(&self, refresh: bool) -> Result<String, String> {
        let mut cached = self.token.lock().await;
        if !refresh
            && let Some(token) = cached.as_ref()
            && token.expires > Instant::now()
        {
            return Ok(token.value.clone());
        }
        let now = chrono::Utc::now().timestamp();
        let claims = json!({
            "iss": self.client_email,
            "scope": SCOPE,
            "aud": self.token_uri,
            "iat": now,
            "exp": now + 3600,
        });
        let assertion = encode(&Header::new(Algorithm::RS256), &claims, &self.key)
            .map_err(|error| format!("signing the FCM sign-in: {error}"))?;
        let call = Call::start(&self.calls, Operation::PushSignIn);
        let (status, answer) = self.sign_in(&assertion).await;
        call.finish(status, answer.as_ref().err().cloned());
        let token = answer?;
        let lifetime = Duration::from_secs(token.expires_in).saturating_sub(EARLY_REFRESH);
        *cached = Some(AccessToken {
            value: token.access_token.clone(),
            expires: Instant::now() + lifetime,
        });
        Ok(token.access_token)
    }

    /// The HTTP status, if there was an answer, and the token or what is wrong.
    async fn sign_in(&self, assertion: &str) -> (Option<u16>, Result<TokenResponse, String>) {
        let body = format!(
            "grant_type={}&assertion={assertion}",
            "urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer"
        );
        let sent = self
            .client
            .post(&self.token_uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await;
        let response = match sent {
            Ok(response) => response,
            Err(error) => {
                return (
                    None,
                    Err(format!("FCM sign-in failed: {}", with_causes(&error))),
                );
            }
        };
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        let answer = if status.is_success() {
            serde_json::from_str(&text).map_err(|error| format!("FCM sign-in answer: {error}"))
        } else {
            Err(format!(
                "FCM sign-in was refused ({status}); check FCM_CREDENTIALS_FILE"
            ))
        };
        (Some(status.as_u16()), answer)
    }

    /// One message, noted in the call log. A device that is gone is not a
    /// failed call: FCM did what it should.
    async fn post(&self, body: &Value, token: &str) -> Result<(u16, String), String> {
        let call = Call::start(&self.calls, Operation::PushSend);
        let answer = self.request(body, token).await;
        let (status, error) = match &answer {
            Ok((status, text)) => (
                Some(*status),
                match classify(*status, text) {
                    SendResult::Sent | SendResult::InvalidToken => None,
                    SendResult::Unavailable(reason) | SendResult::Rejected(reason) => Some(reason),
                },
            ),
            Err(reason) => (None, Some(reason.clone())),
        };
        call.finish(status, error);
        answer
    }

    async fn request(&self, body: &Value, token: &str) -> Result<(u16, String), String> {
        let url = format!(
            "{}/v1/projects/{}/messages:send",
            self.base_url, self.project_id
        );
        let response = self
            .client
            .post(url)
            .bearer_auth(token)
            .header("content-type", "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|error| format!("FCM could not be reached: {}", with_causes(&error)))?;
        let status = response.status().as_u16();
        Ok((status, response.text().await.unwrap_or_default()))
    }
}

#[async_trait]
impl ServiceCheck for FcmSender {
    /// A new sign-in, not the cached one: it shows that the key still works.
    async fn check(&self) -> ServiceState {
        match self.access_token(true).await {
            Ok(_) => ServiceState::Working(format!(
                "Google accepts the key of the project {}.",
                self.project_id
            )),
            Err(reason) => ServiceState::Failed(reason),
        }
    }
}

#[async_trait]
impl PushSender for FcmSender {
    fn mode(&self) -> SenderMode {
        SenderMode::Live {
            project_id: self.project_id.clone(),
        }
    }

    async fn send(&self, message: &OutgoingPush) -> SendResult {
        let body = fcm_message(message);
        let token = match self.access_token(false).await {
            Ok(token) => token,
            Err(reason) => return SendResult::Unavailable(reason),
        };
        let answer = match self.post(&body, &token).await {
            // An access token revoked early: sign in again once.
            Ok((401, _)) => match self.access_token(true).await {
                Ok(token) => self.post(&body, &token).await,
                Err(reason) => return SendResult::Unavailable(reason),
            },
            other => other,
        };
        match answer {
            Ok((status, text)) => classify(status, &text),
            Err(reason) => SendResult::Unavailable(reason),
        }
    }
}

/// The HTTP v1 body for one device.
#[must_use]
pub fn fcm_message(message: &OutgoingPush) -> Value {
    let label = message.push_id.to_string();
    let mut body = json!({
        "token": message.token,
        "data": message.data,
        "fcm_options": { "analytics_label": label },
    });
    match message.platform {
        Platform::Ios => {
            let mut alert = json!({
                "alert": { "title": message.title, "body": message.body },
                "sound": "default",
            });
            let mut apns = json!({
                "headers": { "apns-priority": "10", "apns-push-type": "alert" },
            });
            if let Some(image) = &message.image_url {
                // Lets a Notification Service Extension attach the image.
                alert["mutable-content"] = json!(1);
                apns["fcm_options"] = json!({ "image": image });
            }
            apns["payload"] = json!({ "aps": alert });
            body["apns"] = apns;
        }
        // Data only: the Android app shows the notification itself.
        _ => body["android"] = json!({ "priority": "HIGH", "ttl": TTL }),
    }
    json!({ "message": body })
}

/// What an FCM answer means for this message.
#[must_use]
pub fn classify(status: u16, body: &str) -> SendResult {
    if (200..300).contains(&status) {
        return SendResult::Sent;
    }
    let error: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let message = error["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let code = error["error"]["details"]
        .as_array()
        .and_then(|details| {
            details
                .iter()
                .find_map(|detail| detail["errorCode"].as_str().map(str::to_owned))
        })
        .unwrap_or_default();
    match (status, code.as_str()) {
        // Uninstalled or rotated; or a token of another Firebase project.
        (_, "UNREGISTERED" | "SENDER_ID_MISMATCH") | (404, _) => SendResult::InvalidToken,
        (400, "INVALID_ARGUMENT") if message.contains("registration token") => {
            SendResult::InvalidToken
        }
        (429 | 500..=599, _) | (_, "QUOTA_EXCEEDED" | "UNAVAILABLE" | "INTERNAL") => {
            SendResult::Unavailable(format!("FCM answered {status}; sending resumes later"))
        }
        (401 | 403, _) | (_, "THIRD_PARTY_AUTH_ERROR") => SendResult::Unavailable(format!(
            "FCM refused the server's credentials ({status}{}); check FCM_CREDENTIALS_FILE and the APNs key",
            if code.is_empty() {
                String::new()
            } else {
                format!(", {code}")
            }
        )),
        _ => SendResult::Rejected(if message.is_empty() {
            format!("FCM answered {status}")
        } else {
            message
        }),
    }
}

/// The sender for this environment: FCM with a credentials file; without
/// one, the log in UAT and nothing in PROD.
pub fn sender(
    env: AppEnv,
    credentials_file: Option<&str>,
    calls: &Arc<CallRecorder>,
) -> AppResult<Arc<dyn PushSender>> {
    Ok(match (credentials_file, env) {
        (Some(path), _) => Arc::new(FcmSender::from_file(path, calls.clone())?),
        (None, AppEnv::Prod) => Arc::new(LogPushSender::off()),
        (None, _) => Arc::new(LogPushSender::log_only()),
    })
}

/// No FCM: UAT writes each message to the log (no token, no text), PROD
/// refuses to send.
pub struct LogPushSender {
    mode: SenderMode,
}

impl LogPushSender {
    #[must_use]
    pub fn log_only() -> Self {
        Self {
            mode: SenderMode::LogOnly,
        }
    }

    #[must_use]
    pub fn off() -> Self {
        Self {
            mode: SenderMode::Off,
        }
    }
}

#[async_trait]
impl ServiceCheck for LogPushSender {
    async fn check(&self) -> ServiceState {
        let instead = if self.mode == SenderMode::Off {
            "pushes can't be sent"
        } else {
            "pushes are written to the log"
        };
        ServiceState::Off(format!("FCM_CREDENTIALS_FILE is not set: {instead}."))
    }
}

#[async_trait]
impl PushSender for LogPushSender {
    fn mode(&self) -> SenderMode {
        self.mode.clone()
    }

    async fn send(&self, message: &OutgoingPush) -> SendResult {
        if self.mode == SenderMode::Off {
            return SendResult::Unavailable("push is not set up (FCM_CREDENTIALS_FILE)".into());
        }
        tracing::info!(
            push_id = %message.push_id,
            platform = message.platform.as_str(),
            kind = message.data.get("type").map_or("", String::as_str),
            "push not sent: no FCM_CREDENTIALS_FILE (log only)"
        );
        SendResult::Sent
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        sync::{Arc, Mutex as StdMutex},
    };

    use rsa::{RsaPrivateKey, pkcs8::EncodePrivateKey, rand_core::OsRng};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use uuid::Uuid;

    use super::*;

    fn message(platform: Platform, image: Option<&str>) -> OutgoingPush {
        OutgoingPush {
            token: "device-token".into(),
            platform,
            push_id: Uuid::nil(),
            title: "Offer".into(),
            body: "Half price".into(),
            image_url: image.map(str::to_owned),
            data: BTreeMap::from([("type".to_owned(), "default".to_owned())]),
        }
    }

    #[test]
    fn android_gets_data_only_and_ios_an_alert() {
        let android = fcm_message(&message(Platform::Android, None));
        let ios = fcm_message(&message(Platform::Ios, Some("https://abc.com/a.png")));

        assert_eq!(android["message"]["android"]["priority"], "HIGH");
        assert!(
            android["message"].get("notification").is_none(),
            "data only"
        );
        assert_eq!(android["message"]["data"]["type"], "default");
        assert_eq!(
            android["message"]["fcm_options"]["analytics_label"],
            Uuid::nil().to_string()
        );
        let aps = &ios["message"]["apns"]["payload"]["aps"];
        assert_eq!(aps["alert"]["title"], "Offer");
        assert_eq!(aps["mutable-content"], 1);
        assert_eq!(
            ios["message"]["apns"]["fcm_options"]["image"],
            "https://abc.com/a.png"
        );
        assert_eq!(
            ios["message"]["data"]["type"], "default",
            "the app reads the same data"
        );
    }

    #[test]
    fn answers_are_classified() {
        let error = |status: u16, code: &str, message: &str| {
            classify(
                status,
                &json!({"error": {"message": message, "details": [{"errorCode": code}]}})
                    .to_string(),
            )
        };

        assert_eq!(classify(200, "{}"), SendResult::Sent);
        assert_eq!(error(404, "UNREGISTERED", "gone"), SendResult::InvalidToken);
        assert_eq!(
            error(403, "SENDER_ID_MISMATCH", "other project"),
            SendResult::InvalidToken
        );
        assert_eq!(
            error(
                400,
                "INVALID_ARGUMENT",
                "The registration token is not a valid FCM registration token"
            ),
            SendResult::InvalidToken
        );
        assert_eq!(
            error(400, "INVALID_ARGUMENT", "Invalid value at 'message.data'"),
            SendResult::Rejected("Invalid value at 'message.data'".into())
        );
        assert!(matches!(
            error(503, "UNAVAILABLE", ""),
            SendResult::Unavailable(_)
        ));
        assert!(matches!(classify(429, ""), SendResult::Unavailable(_)));
        assert!(
            matches!(error(401, "THIRD_PARTY_AUTH_ERROR", ""), SendResult::Unavailable(m) if m.contains("APNs"))
        );
    }

    /// A one-route-per-path HTTP server; records each request's path and body.
    async fn fake_google(
        answers: Vec<(&'static str, u16, String)>,
    ) -> (String, Arc<StdMutex<Vec<(String, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            for (path, status, body) in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0_u8; 8192];
                loop {
                    let read = socket.read(&mut buffer).await.unwrap();
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().ok())?
                            })
                            .unwrap_or(0);
                        if rest.len() >= length {
                            let first = head.lines().next().unwrap_or_default().to_owned();
                            assert!(first.contains(path), "{first} should be {path}");
                            log.lock().unwrap().push((first, rest.to_owned()));
                            break;
                        }
                    }
                }
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        (address, seen)
    }

    fn account(token_uri: &str) -> String {
        let key = RsaPrivateKey::new(&mut OsRng, 2048).expect("key");
        let pem = key.to_pkcs8_pem(rsa::pkcs8::LineEnding::LF).expect("pem");
        json!({
            "type": "service_account",
            "project_id": "kmp-uat",
            "client_email": "push@kmp-uat.iam.gserviceaccount.com",
            "private_key": pem.as_str(),
            "token_uri": token_uri,
        })
        .to_string()
    }

    #[tokio::test]
    async fn signs_in_once_and_sends_to_the_project() {
        let token = json!({"access_token": "ya29.test", "expires_in": 3600}).to_string();
        let (google, seen) = fake_google(vec![
            ("/token", 200, token),
            (
                "/v1/projects/kmp-uat/messages:send",
                200,
                r#"{"name":"m/1"}"#.into(),
            ),
            (
                "/v1/projects/kmp-uat/messages:send",
                404,
                json!({"error": {"message": "gone", "details": [{"errorCode": "UNREGISTERED"}]}})
                    .to_string(),
            ),
        ])
        .await;
        let calls = Arc::new(CallRecorder::default());
        let sender =
            FcmSender::from_json(&account(&format!("{google}/token")), &google, calls.clone())
                .unwrap();

        let first = sender.send(&message(Platform::Android, None)).await;
        let second = sender.send(&message(Platform::Android, None)).await;

        assert_eq!(first, SendResult::Sent);
        assert_eq!(second, SendResult::InvalidToken);
        assert_eq!(
            sender.mode(),
            SenderMode::Live {
                project_id: "kmp-uat".into()
            }
        );
        let noted = calls.take();
        let tallies: Vec<_> = noted
            .tallies
            .iter()
            .map(|((_, operation), tally)| (*operation, tally.calls, tally.failures))
            .collect();
        assert_eq!(
            tallies,
            [(Operation::PushSignIn, 1, 0), (Operation::PushSend, 2, 0)],
            "a device that is gone is not a failed call"
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3, "one sign-in for both messages");
        assert!(seen[0].1.starts_with(
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=ey"
        ));
        let sent: Value = serde_json::from_str(&seen[1].1).unwrap();
        assert_eq!(sent["message"]["token"], "device-token");
    }

    #[tokio::test]
    async fn the_check_signs_in_again_and_sends_nothing() {
        let token = json!({"access_token": "ya29.test", "expires_in": 3600}).to_string();
        let (google, seen) = fake_google(vec![
            ("/token", 200, token),
            ("/token", 400, r#"{"error":"invalid_grant"}"#.into()),
        ])
        .await;
        let key = account(&format!("{google}/token"));
        let sender = FcmSender::from_json(&key, &google, Arc::default()).unwrap();

        let working = sender.check().await;
        let refused = sender.check().await;
        assert!(matches!(working, ServiceState::Working(m) if m.contains("kmp-uat")));
        assert!(matches!(refused, ServiceState::Failed(m) if m.contains("refused")));
        assert_eq!(seen.lock().unwrap().len(), 2);
        let off = LogPushSender::off().check().await;
        assert!(matches!(off, ServiceState::Off(_)));
    }

    #[tokio::test]
    async fn a_refused_sign_in_waits_for_later() {
        let (google, _) =
            fake_google(vec![("/token", 400, r#"{"error":"invalid_grant"}"#.into())]).await;
        let calls = Arc::new(CallRecorder::default());
        let sender =
            FcmSender::from_json(&account(&format!("{google}/token")), &google, calls.clone())
                .unwrap();

        let result = sender.send(&message(Platform::Ios, None)).await;

        assert!(matches!(result, SendResult::Unavailable(m) if m.contains("FCM_CREDENTIALS_FILE")));
        let noted = calls.take().calls;
        assert_eq!(noted[0].status, Some(400));
        assert!(noted[0].error.as_deref().unwrap().contains("refused"));
    }

    #[test]
    fn bad_credentials_are_reported_at_start() {
        assert!(FcmSender::from_json("{}", FCM_BASE_URL, Arc::default()).is_err());
        assert!(
            FcmSender::from_json(
                &json!({"project_id": "p", "client_email": "e", "private_key": "nope"}).to_string(),
                FCM_BASE_URL,
                Arc::default()
            )
            .is_err()
        );
    }
}
