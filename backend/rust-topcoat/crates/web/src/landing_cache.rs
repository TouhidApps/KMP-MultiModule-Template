//! The landing page (`GET /`) from memory: ready HTML per language, so a
//! visit reads nothing from the database (roadmap 6.1b).
//!
//! - **What it shows** is read in one go ([`LandingData`]): the content from
//!   `/admin/landing`, the store links, the FAQs and the contact switch.
//!   Nothing on the page depends on the visitor.
//! - **A change on this server**: every admin change ([`LandingCache::changed`],
//!   called from the admin layer) makes the next visit read and render the
//!   page once.
//! - **Other servers** compare what the page shows every 15 seconds
//!   ([`keep_fresh`]), and render it again when it changed. They also render
//!   it at startup.
//! - **The database is down**: the page already shown stays. With none yet,
//!   the built-in texts are shown, without store links or FAQs, until a check
//!   can read the database.
//! - **Cookie answers**: the page differs while a visitor is asked about
//!   cookies, accepted or rejected them, so each is kept as its own copy
//!   (`Vary: Cookie, Sec-GPC`).
//! - Browsers ask on every visit (`Cache-Control: no-cache`) and get an empty
//!   `304` while the `ETag` is the same.

use std::{
    collections::HashMap,
    fmt::Write as _,
    sync::{
        Arc, Mutex, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use app_core::{
    error::AppResult,
    locale::{Locale, Locales},
};
use app_domain::{
    app_status::{AppStatusService, ReleasePolicy},
    faqs::{Faq, FaqsService},
    feedback::settings::CONTACT_FORM,
    landing::{LandingContent, LandingService, settings::GOOGLE_ANALYTICS_ID},
    settings::SettingsService,
    shared::sha256,
};
use topcoat::{
    Result,
    router::{Body, Router, header::HOST, request::Request},
};

/// How often a server compares what the page shows with the database.
pub const CHECK_EVERY: Duration = Duration::from_secs(15);

/// Everything the landing page shows, read in one go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandingData {
    /// With the built-in text where admins left a field empty.
    pub content: LandingContent,
    pub policies: Vec<ReleasePolicy>,
    /// The shown ones, in order.
    pub faqs: Vec<Faq>,
    pub contact_form: bool,
    /// Not shown, but whether visitors are asked about cookies depends on
    /// it ([`crate::consent`]), so a change on another server renders again.
    pub google_analytics_id: String,
}

/// One language of the page, ready to send.
#[derive(Debug)]
pub struct CachedPage {
    pub html: String,
    /// Quoted, as sent in the `ETag` header.
    pub etag: String,
    generation: u64,
}

impl CachedPage {
    /// Whether an `If-None-Match` header names this page.
    #[must_use]
    pub fn matches(&self, if_none_match: &str) -> bool {
        if_none_match
            .split(',')
            .map(|tag| tag.trim().trim_start_matches("W/"))
            .any(|tag| tag == self.etag || tag == "*")
    }
}

/// Where [`LandingData`] comes from.
pub struct LandingSources {
    pub landing: Arc<LandingService>,
    pub faqs: Arc<FaqsService>,
    pub app_status: Arc<AppStatusService>,
    pub settings: Arc<SettingsService>,
}

pub struct LandingCache {
    sources: LandingSources,
    /// Goes up when the pages may be out of date.
    generation: AtomicU64,
    /// What the pages were last read from; `None` when they must be read
    /// again (after a change, or while the database could not be read).
    seen: Mutex<Option<LandingData>>,
    /// By language code.
    pages: RwLock<HashMap<String, Arc<CachedPage>>>,
    /// One render at a time; others wait for it and take its page.
    render: tokio::sync::Mutex<()>,
}

impl LandingCache {
    #[must_use]
    pub fn new(sources: LandingSources) -> Self {
        Self {
            sources,
            generation: AtomicU64::new(1),
            seen: Mutex::new(None),
            pages: RwLock::new(HashMap::new()),
            render: tokio::sync::Mutex::new(()),
        }
    }

    /// Reads everything the page shows from the database.
    pub async fn load(&self) -> AppResult<LandingData> {
        let sources = &self.sources;
        let (landing, policies, faqs, settings) = tokio::try_join!(
            sources.landing.current(),
            sources.app_status.release_policies(),
            sources.faqs.active(),
            sources.settings.snapshot(),
        )?;
        Ok(LandingData {
            content: landing.content,
            policies,
            faqs,
            contact_form: settings.bool(&CONTACT_FORM),
            google_analytics_id: settings.text(&GOOGLE_ANALYTICS_ID).to_owned(),
        })
    }

    /// What a new project shows: no database needed.
    fn built_in(&self) -> LandingData {
        LandingData {
            content: self.sources.landing.filled(LandingContent::default()),
            policies: Vec::new(),
            faqs: Vec::new(),
            contact_form: false,
            google_analytics_id: String::new(),
        }
    }

    /// Something the page may show has changed: the next visit reads and
    /// renders it again.
    pub fn changed(&self) {
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Reads what the page shows and compares it with what it was rendered
    /// from. `true` when it changed (the next visit renders it again); a
    /// failed read changes nothing.
    pub async fn check(&self) -> bool {
        let data = match self.load().await {
            Ok(data) => data,
            Err(error) => {
                tracing::warn!(%error, "could not check the landing page");
                return false;
            }
        };
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.as_ref() == Some(&data) {
            return false;
        }
        *seen = Some(data);
        drop(seen);
        self.generation.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn current(&self, key: &str) -> Option<Arc<CachedPage>> {
        let generation = self.generation.load(Ordering::SeqCst);
        self.pages
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .filter(|page| page.generation == generation)
            .cloned()
    }

    fn store(&self, key: &str, html: String, generation: u64) -> Arc<CachedPage> {
        let hash = sha256(&[&html]);
        let etag = format!(
            "\"{}\"",
            hash[..8].iter().fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            })
        );
        let page = Arc::new(CachedPage {
            html,
            etag,
            generation,
        });
        self.pages
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), page.clone());
        page
    }

    /// The page kept as `key` (one per language and cookie answer, such as
    /// `bn|ask`): from memory, or rendered by `render` from what it shows. A page that can't be read or rendered keeps the one shown
    /// before, if any.
    pub async fn page(
        &self,
        key: &str,
        render: impl AsyncFnOnce(LandingData) -> Result<String>,
    ) -> Result<Arc<CachedPage>> {
        if let Some(page) = self.current(key) {
            return Ok(page);
        }
        let _one_at_a_time = self.render.lock().await;
        if let Some(page) = self.current(key) {
            return Ok(page);
        }
        let generation = self.generation.load(Ordering::SeqCst);
        let previous = self
            .pages
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned();
        let seen = self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let data = match seen {
            Some(data) => data,
            None => {
                match self.load().await {
                    Ok(data) => {
                        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some(data.clone());
                        data
                    }
                    Err(error) => {
                        // `seen` stays empty, so the next check renders again.
                        tracing::warn!(%error, "could not read the landing page");
                        if let Some(previous) = previous {
                            return Ok(self.store(key, previous.html.clone(), generation));
                        }
                        self.built_in()
                    }
                }
            }
        };
        match render(data).await {
            Ok(html) => Ok(self.store(key, html, generation)),
            Err(error) => match previous {
                Some(previous) => {
                    tracing::warn!("could not render the landing page; the last one stays");
                    Ok(self.store(key, previous.html.clone(), generation))
                }
                None => Err(error),
            },
        }
    }
}

/// Renders the page in each of `locales` at startup, then compares every
/// [`CHECK_EVERY`] and renders again after a change, so visitors don't wait
/// for it. Runs until the server stops.
pub async fn keep_fresh(cache: Arc<LandingCache>, router: Router, locales: Locales) {
    warm(&router, locales.all()).await;
    let mut every = tokio::time::interval(CHECK_EVERY);
    every.tick().await;
    loop {
        every.tick().await;
        if cache.check().await {
            warm(&router, locales.all()).await;
        }
    }
}

/// Asks for `/` and `/{language}` for each other language (the first is
/// the default) like a browser loading it ahead, which is not counted as a
/// visit.
pub async fn warm(router: &Router, locales: &[Locale]) {
    let paths = locales.iter().skip(1).map(|locale| format!("/{locale}"));
    for path in std::iter::once("/".to_owned()).chain(paths) {
        let request = Request::builder()
            .uri(path.as_str())
            .header(HOST, "localhost")
            .header("sec-purpose", "prefetch")
            .body(Body::empty());
        if let Ok(request) = request {
            let response = router.handle(request).await;
            if !response.status().is_success() {
                tracing::warn!(%path, status = %response.status(), "could not render the landing page");
            }
        }
    }
}
