//! Google and Apple ID tokens, checked against the providers' published keys.
//!
//! A token passes only when it is signed with RS256 by a current key of the
//! provider (`kid` in its JWKS), its issuer is the provider, its audience is
//! one of our client ids, it has not expired (one minute of leeway) and, when
//! the app sent a nonce, the token carries it. Keys are cached for six hours
//! and fetched again when a token names an unknown key (keys rotate).

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{
    config::SignInProviders,
    error::{AppError, AppResult},
};
use app_domain::{
    outgoing_calls::{CallRecorder, Operation},
    users::account::{IdTokenVerifier, IdentityProvider, VerifiedIdentity},
};
use async_trait::async_trait;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;

use crate::outgoing::{Call, with_causes};

const KEYS_TTL: Duration = Duration::from_hours(6);
/// An unknown `kid` refetches the keys at most this often.
const REFETCH_MIN: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Where a provider publishes its keys, and who issues its tokens.
#[derive(Debug, Clone)]
pub struct ProviderSettings {
    pub jwks_url: String,
    pub issuers: Vec<String>,
    /// Accepted audiences: our client ids. Empty turns the provider off.
    pub audiences: Vec<String>,
}

impl ProviderSettings {
    #[must_use]
    pub fn google(client_ids: Vec<String>) -> Self {
        Self {
            jwks_url: "https://www.googleapis.com/oauth2/v3/certs".into(),
            issuers: vec![
                "https://accounts.google.com".into(),
                "accounts.google.com".into(),
            ],
            audiences: client_ids,
        }
    }

    #[must_use]
    pub fn apple(client_ids: Vec<String>) -> Self {
        Self {
            jwks_url: "https://appleid.apple.com/auth/keys".into(),
            issuers: vec!["https://appleid.apple.com".into()],
            audiences: client_ids,
        }
    }
}

struct CachedKeys {
    keys: JwkSet,
    fetched_at: Instant,
}

pub struct JwksIdTokenVerifier {
    client: reqwest::Client,
    providers: HashMap<IdentityProvider, ProviderSettings>,
    cache: RwLock<HashMap<IdentityProvider, CachedKeys>>,
    calls: Arc<CallRecorder>,
}

impl JwksIdTokenVerifier {
    pub fn new(config: &SignInProviders, calls: Arc<CallRecorder>) -> AppResult<Self> {
        Ok(Self::with_providers(
            HashMap::from([
                (
                    IdentityProvider::Google,
                    ProviderSettings::google(config.google_client_ids.clone()),
                ),
                (
                    IdentityProvider::Apple,
                    ProviderSettings::apple(config.apple_client_ids.clone()),
                ),
            ]),
            reqwest::Client::builder()
                .timeout(FETCH_TIMEOUT)
                .build()
                .map_err(AppError::internal)?,
            calls,
        ))
    }

    #[must_use]
    pub fn with_providers(
        providers: HashMap<IdentityProvider, ProviderSettings>,
        client: reqwest::Client,
        calls: Arc<CallRecorder>,
    ) -> Self {
        Self {
            client,
            providers,
            cache: RwLock::default(),
            calls,
        }
    }

    fn settings(&self, provider: IdentityProvider) -> AppResult<&ProviderSettings> {
        self.providers
            .get(&provider)
            .filter(|settings| !settings.audiences.is_empty())
            .ok_or(AppError::Unauthorized)
    }

    async fn keys(&self, provider: IdentityProvider, kid: &str) -> AppResult<JwkSet> {
        {
            let cache = self.cache.read().await;
            if let Some(cached) = cache.get(&provider) {
                let fresh = cached.fetched_at.elapsed() < KEYS_TTL;
                let knows_kid = cached.keys.find(kid).is_some();
                let recently = cached.fetched_at.elapsed() < REFETCH_MIN;
                if fresh && (knows_kid || recently) {
                    return Ok(cached.keys.clone());
                }
            }
        }
        let settings = self.settings(provider)?;
        let operation = match provider {
            IdentityProvider::Google => Operation::GoogleKeys,
            IdentityProvider::Apple => Operation::AppleKeys,
        };
        let call = Call::start(&self.calls, operation);
        let (status, answer) = self.fetch(&settings.jwks_url).await;
        call.finish(status, answer.as_ref().err().cloned());
        let keys = answer.map_err(AppError::internal)?;
        self.cache.write().await.insert(
            provider,
            CachedKeys {
                keys: keys.clone(),
                fetched_at: Instant::now(),
            },
        );
        Ok(keys)
    }

    /// The HTTP status, if there was an answer, and the keys or what is wrong.
    async fn fetch(&self, url: &str) -> (Option<u16>, Result<JwkSet, String>) {
        let response = match self.client.get(url).send().await {
            Ok(response) => response,
            Err(error) => return (None, Err(with_causes(&error))),
        };
        let status = response.status();
        let keys = if status.is_success() {
            match response.bytes().await {
                Ok(body) => serde_json::from_slice(&body)
                    .map_err(|error| format!("the keys can't be read: {error}")),
                Err(error) => Err(with_causes(&error)),
            }
        } else {
            Err(format!("the keys could not be fetched ({status})"))
        };
        (Some(status.as_u16()), keys)
    }
}

#[async_trait]
impl IdTokenVerifier for JwksIdTokenVerifier {
    fn is_enabled(&self, provider: IdentityProvider) -> bool {
        self.settings(provider).is_ok()
    }

    async fn verify(
        &self,
        provider: IdentityProvider,
        id_token: &str,
        nonce: Option<&str>,
    ) -> AppResult<VerifiedIdentity> {
        let settings = self.settings(provider)?;
        let kid = decode_header(id_token)
            .ok()
            .and_then(|header| header.kid)
            .ok_or(AppError::Unauthorized)?;
        let keys = self.keys(provider, &kid).await?;
        check_token(provider, settings, &keys, id_token, nonce)
    }
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    /// Google sends a boolean, Apple a boolean or `"true"`.
    email_verified: Option<serde_json::Value>,
    nonce: Option<String>,
    name: Option<String>,
}

/// Checks one token against known keys. Every failure is `Unauthorized`;
/// the reason is logged at debug level only.
pub fn check_token(
    provider: IdentityProvider,
    settings: &ProviderSettings,
    keys: &JwkSet,
    id_token: &str,
    nonce: Option<&str>,
) -> AppResult<VerifiedIdentity> {
    let refuse = |reason: &str| {
        tracing::debug!(%provider, reason, "ID token refused");
        AppError::Unauthorized
    };
    let header = decode_header(id_token).map_err(|_| refuse("unreadable header"))?;
    if header.alg != Algorithm::RS256 {
        return Err(refuse("not RS256"));
    }
    let jwk = header
        .kid
        .as_deref()
        .and_then(|kid| keys.find(kid))
        .ok_or_else(|| refuse("unknown key"))?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| refuse("unusable key"))?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_audience(&settings.audiences);
    validation.set_issuer(&settings.issuers);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let claims = decode::<Claims>(id_token, &key, &validation)
        .map_err(|error| refuse(&error.to_string()))?
        .claims;

    match (nonce, claims.nonce.as_deref()) {
        (Some(raw), Some(found)) if found == raw || found == sha256_hex(raw) => {}
        (None, None) => {}
        _ => return Err(refuse("nonce mismatch")),
    }
    if claims.sub.is_empty() {
        return Err(refuse("empty subject"));
    }
    let email_verified = match claims.email_verified {
        Some(serde_json::Value::Bool(value)) => value,
        Some(serde_json::Value::String(value)) => value == "true",
        _ => false,
    };
    Ok(VerifiedIdentity {
        provider,
        subject: claims.sub,
        email: claims.email.map(|email| email.trim().to_lowercase()),
        email_verified,
        name: claims.name,
    })
}

fn sha256_hex(value: &str) -> String {
    use std::fmt::Write as _;

    Sha256::digest(value.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use jsonwebtoken::{EncodingKey, Header, encode};
    use rsa::{
        RsaPrivateKey, pkcs1::EncodeRsaPrivateKey, rand_core::OsRng, traits::PublicKeyParts,
    };
    use serde_json::{Value, json};

    use super::*;

    const KID: &str = "test-key";
    const CLIENT: &str = "client.apps.googleusercontent.com";

    /// A throwaway key, made once per test run; never stored anywhere.
    fn key() -> &'static (EncodingKey, JwkSet) {
        static KEY: OnceLock<(EncodingKey, JwkSet)> = OnceLock::new();
        KEY.get_or_init(|| {
            let private = RsaPrivateKey::new(&mut OsRng, 2048).expect("key");
            let pem = private
                .to_pkcs1_pem(rsa::pkcs1::LineEnding::default())
                .expect("pem");
            let b64 = |bytes: Vec<u8>| {
                use base64::Engine as _;
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
            };
            let jwks: JwkSet = serde_json::from_value(json!({"keys": [{
                "kty": "RSA", "use": "sig", "alg": "RS256", "kid": KID,
                "n": b64(private.n().to_bytes_be()),
                "e": b64(private.e().to_bytes_be()),
            }]}))
            .expect("jwks");
            (
                EncodingKey::from_rsa_pem(pem.as_bytes()).expect("encoding key"),
                jwks,
            )
        })
    }

    fn token(claims: &Value) -> String {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(KID.into());
        encode(&header, claims, &key().0).expect("token")
    }

    fn claims() -> Value {
        let now = chrono::Utc::now().timestamp();
        json!({
            "iss": "https://accounts.google.com",
            "aud": CLIENT,
            "sub": "1234567890",
            "email": "Ada@Example.com",
            "email_verified": true,
            "name": "Ada",
            "iat": now,
            "exp": now + 3600,
        })
    }

    fn check(claims: &Value, nonce: Option<&str>) -> AppResult<VerifiedIdentity> {
        check_token(
            IdentityProvider::Google,
            &ProviderSettings::google(vec![CLIENT.into()]),
            &key().1,
            &token(claims),
            nonce,
        )
    }

    fn with(mut claims: Value, key: &str, value: Value) -> Value {
        claims[key] = value;
        claims
    }

    #[test]
    fn a_good_token_gives_the_identity() {
        let identity = check(&claims(), None).unwrap();

        assert_eq!(identity.subject, "1234567890");
        assert_eq!(identity.email.as_deref(), Some("ada@example.com"));
        assert!(identity.email_verified);
        assert_eq!(identity.name.as_deref(), Some("Ada"));
    }

    #[test]
    fn wrong_audience_issuer_or_expiry_is_refused() {
        let past = chrono::Utc::now().timestamp() - 3600;

        assert!(check(&with(claims(), "aud", json!("someone-else")), None).is_err());
        assert!(check(&with(claims(), "iss", json!("https://evil.example")), None).is_err());
        assert!(check(&with(claims(), "exp", json!(past)), None).is_err());
    }

    #[test]
    fn a_token_signed_by_another_key_is_refused() {
        let good = token(&claims());
        let (head, rest) = good.split_once('.').unwrap();
        let (body, _signature) = rest.split_once('.').unwrap();
        let forged = format!("{head}.{body}.AAAA");

        let result = check_token(
            IdentityProvider::Google,
            &ProviderSettings::google(vec![CLIENT.into()]),
            &key().1,
            &forged,
            None,
        );

        assert!(result.is_err());
    }

    #[test]
    fn the_nonce_must_match_raw_or_hashed() {
        let raw = "app-nonce";
        let plain = with(claims(), "nonce", json!(raw));
        let hashed = with(claims(), "nonce", json!(sha256_hex(raw)));

        assert!(check(&plain, Some(raw)).is_ok());
        assert!(check(&hashed, Some(raw)).is_ok(), "Apple's convention");
        assert!(check(&plain, Some("other")).is_err());
        assert!(
            check(&plain, None).is_err(),
            "a token with a nonce needs it"
        );
        assert!(check(&claims(), Some(raw)).is_err(), "a nonce was expected");
    }

    #[test]
    fn apple_style_string_booleans_are_read() {
        let apple = with(claims(), "email_verified", json!("true"));
        let unverified = with(claims(), "email_verified", json!("false"));

        assert!(check(&apple, None).unwrap().email_verified);
        assert!(!check(&unverified, None).unwrap().email_verified);
    }

    #[test]
    fn providers_without_client_ids_are_off() {
        let verifier = JwksIdTokenVerifier::new(
            &SignInProviders {
                google_client_ids: vec![CLIENT.into()],
                apple_client_ids: vec![],
            },
            Arc::default(),
        )
        .unwrap();

        assert!(verifier.is_enabled(IdentityProvider::Google));
        assert!(!verifier.is_enabled(IdentityProvider::Apple));
    }
}
