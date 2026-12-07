//! Dub.co API client for Laravel for Rust: short links (create, list, info, update, delete, bulk
//! create) and click analytics, by country and by device.

use std::fmt;
use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::Value;

/// Package config, read from `DUB_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DubConfig {
    /// `DUB_API_KEY`, sent as a bearer token.
    pub api_key: String,
    /// `DUB_API_URL`, default `https://api.dub.co`.
    pub api_url: String,
    /// `DUB_TIMEOUT` (seconds), default 8.
    pub timeout: Duration,
}

impl Default for DubConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            api_url: "https://api.dub.co".into(),
            timeout: Duration::from_secs(8),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum DubError {
    /// HTTP 429; `retry_after` seconds from `Retry-After` (60 when missing).
    RateLimited {
        retry_after: u64,
    },
    /// Dub refused the call: its `error.message`, the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for DubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RateLimited { retry_after } => {
                write!(f, "Dub API rate limit hit; retry in {retry_after}s")
            }
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Dub request failed: {error}"),
        }
    }
}

impl std::error::Error for DubError {}

pub type Result<T> = std::result::Result<T, DubError>;

/// Query filters (`domain`, `key`, `linkId`, `externalId`, `interval`, `start`, `end`, ...).
pub type Filters<'a> = &'a [(&'a str, String)];

/// Dub.co API client.
#[derive(Debug, Clone, Default)]
pub struct Dub {
    config: DubConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Dub {
    #[must_use]
    pub fn new(config: DubConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.api_url.trim_end_matches('/'))
            .timeout(self.config.timeout)
            .token(&self.config.api_key)
            .accept_json();
        let response = request(pending).send().await.map_err(DubError::Http)?;
        let status = response.status().as_u16();
        if status == 429 {
            let retry_after = response
                .header("retry-after")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(60);
            return Err(DubError::RateLimited { retry_after });
        }
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let message = body["error"]["message"]
                .as_str()
                .or_else(|| body["message"].as_str())
                .map_or_else(|| format!("Dub API error (HTTP {status})."), str::to_owned);
            return Err(DubError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, filters: Filters<'_>) -> Result<Value> {
        let query = filters.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    /// `data`: `{"url": .., "domain": .., "key": .., "externalId": .., "tagIds": [..], ...}`.
    pub async fn create_link(&self, data: Value) -> Result<Value> {
        self.send(|r| r.post("/links").json(data)).await
    }

    pub async fn list_links(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/links", filters).await
    }

    /// One link by `domain` + `key`, `linkId` or `externalId`.
    pub async fn get_link(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/links/info", filters).await
    }

    pub async fn update_link(&self, id: &str, data: Value) -> Result<Value> {
        self.send(|r| r.patch(format!("/links/{id}")).json(data))
            .await
    }

    pub async fn delete_link(&self, id: &str) -> Result<()> {
        self.send(|r| r.delete(format!("/links/{id}")))
            .await
            .map(drop)
    }

    /// `links`: a JSON array of link objects (up to 100).
    pub async fn bulk_create_links(&self, links: Value) -> Result<Value> {
        self.send(|r| r.post("/links/bulk").json(links)).await
    }

    /// Clicks (and leads/sales) over time; filter by `linkId`, `domain`, `interval`, ...
    pub async fn analytics(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/analytics", filters).await
    }

    pub async fn analytics_by_country(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/analytics/country", filters).await
    }

    pub async fn analytics_by_device(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/analytics/device", filters).await
    }
}

/// Reads `DUB_*` and registers a shared [`Dub`] (`Inject<Dub>`).
pub struct DubServiceProvider;

impl ServiceProvider for DubServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = DubConfig::default();
        config.set(DubConfig {
            api_key: env.get("DUB_API_KEY").unwrap_or_default(),
            api_url: env
                .get::<String>("DUB_API_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.api_url),
            timeout: env
                .get::<u64>("DUB_TIMEOUT")
                .map_or(defaults.timeout, Duration::from_secs),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<DubConfig>().clone();
        app.instance(Dub::new(config));
    }
}
