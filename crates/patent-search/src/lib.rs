//! patent-search — patent / prior-art search providers for ZYAL research.
//!
//! This crate is **self-contained**: it has no dependency on `agent-search`, so there is no dependency
//! cycle. It normalises four backends — USPTO PatentsView (free), EPO Open Patent Services, SerpAPI Google
//! Patents, and Lens.org — to one [`PatentHit`] shape. The `agent-search` router registers these via a thin
//! wrapper that converts [`PatentHit`] into its own `SearchHit` (see jekko/crates/agent-search/src/providers).
//!
//! Honesty + safety:
//! - Credentials are read by **env-var name only**; nothing is hardcoded.
//! - A provider with missing credentials does not error — `search` returns an empty response with
//!   `source = "skip_with_receipt"` and a `receipt` explaining what was absent. This mirrors the ZYAL
//!   `research.provider_policy.missing_provider: skip_with_receipt` contract and keeps CI/offline green.
//! - All parsing lives in pure `parse_fixture` functions (tested offline against recorded fixtures); the
//!   async `search` methods just fetch and delegate to them.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;

pub mod providers;

pub use providers::{
    epo_ops::EpoOpsProvider, lens::LensProvider, patentsview::PatentsViewProvider,
    serpapi_patents::SerpApiPatentsProvider,
};

#[derive(Debug, Error)]
pub enum PatentError {
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("request failed: {0}")]
    Request(String),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Url(#[from] url::ParseError),
}

pub type Result<T> = std::result::Result<T, PatentError>;

/// Stable id for each patent backend. snake_case matches the ZYAL `research.provider_policy.allow` tokens
/// (`patentsview`, `epo_ops`, `serpapi_patents`, `lens`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatentProviderId {
    PatentsView,
    EpoOps,
    SerpapiPatents,
    Lens,
}

impl PatentProviderId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PatentsView => "patentsview",
            Self::EpoOps => "epo_ops",
            Self::SerpapiPatents => "serpapi_patents",
            Self::Lens => "lens",
        }
    }
    /// All ids, for enumeration / allow-list construction.
    pub fn all() -> [PatentProviderId; 4] {
        [
            Self::PatentsView,
            Self::EpoOps,
            Self::SerpapiPatents,
            Self::Lens,
        ]
    }
}

impl fmt::Display for PatentProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for PatentProviderId {
    type Err = PatentError;
    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "patentsview" => Ok(Self::PatentsView),
            "epo_ops" | "epo" | "epoops" => Ok(Self::EpoOps),
            "serpapi_patents" | "google_patents" | "serpapi" => Ok(Self::SerpapiPatents),
            "lens" | "lens_org" => Ok(Self::Lens),
            other => Err(PatentError::InvalidResponse(format!(
                "unknown patent provider: {other}"
            ))),
        }
    }
}

/// A normalised patent query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatentQuery {
    pub query: String,
    #[serde(default = "default_max")]
    pub max_results: u32,
    /// Optional jurisdiction filter (US, EP, WO, ...).
    #[serde(default)]
    pub country: Option<String>,
    /// Optional earliest publication date (YYYY-MM-DD).
    #[serde(default)]
    pub date_from: Option<String>,
}

fn default_max() -> u32 {
    10
}

impl PatentQuery {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            max_results: 10,
            country: None,
            date_from: None,
        }
    }
}

/// One normalised patent record. Field names align with agent-search's `SearchHit` (title/url/snippet)
/// plus patent-specific metadata, so the wrapper conversion is a near-direct map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatentHit {
    pub provider: PatentProviderId,
    pub patent_id: String,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub snippet: Option<String>,
    #[serde(default)]
    pub assignee: Option<String>,
    #[serde(default)]
    pub inventors: Vec<String>,
    #[serde(default)]
    pub filing_date: Option<String>,
    #[serde(default)]
    pub publication_date: Option<String>,
    #[serde(default)]
    pub cpc: Vec<String>,
    #[serde(default)]
    pub country: Option<String>,
}

/// A provider response. `source` is `"live"`, `"fixture"`, or `"skip_with_receipt"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatentResponse {
    pub provider: PatentProviderId,
    pub query: String,
    pub source: String,
    pub hits: Vec<PatentHit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
}

impl PatentResponse {
    pub fn skip(provider: PatentProviderId, query: &str, receipt: impl Into<String>) -> Self {
        Self {
            provider,
            query: query.to_string(),
            source: "skip_with_receipt".into(),
            hits: Vec::new(),
            receipt: Some(receipt.into()),
        }
    }
}

/// The provider contract. `search` never panics on missing credentials — it returns a skip receipt.
#[async_trait::async_trait]
pub trait PatentProvider: Send + Sync {
    fn id(&self) -> PatentProviderId;
    /// Whether this backend needs credentials at all (PatentsView does not).
    fn requires_credentials(&self) -> bool;
    /// Whether the required credentials are present in the environment right now.
    fn is_configured(&self) -> bool;
    async fn search(&self, query: &PatentQuery) -> Result<PatentResponse>;
}

/// Config built from env-var **names** only (values never logged or stored).
#[derive(Debug, Clone, Default)]
pub struct PatentSearchConfig {
    pub serpapi_api_key: Option<String>,
    pub epo_ops_key: Option<String>,
    pub epo_ops_secret: Option<String>,
    pub lens_api_token: Option<String>,
}

impl PatentSearchConfig {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Self {
            serpapi_api_key: get("SERPAPI_API_KEY"),
            epo_ops_key: get("EPO_OPS_KEY"),
            epo_ops_secret: get("EPO_OPS_SECRET"),
            lens_api_token: get("LENS_API_TOKEN"),
        }
    }
}

/// Build the full provider set (PatentsView always; the rest carry their credentials, configured or not).
/// Unconfigured providers still answer `search` with a skip receipt so the caller can record coverage.
pub fn all_providers(cfg: &PatentSearchConfig) -> Vec<Box<dyn PatentProvider>> {
    vec![
        Box::new(PatentsViewProvider::new()),
        Box::new(EpoOpsProvider::new(
            cfg.epo_ops_key.clone(),
            cfg.epo_ops_secret.clone(),
        )),
        Box::new(SerpApiPatentsProvider::new(cfg.serpapi_api_key.clone())),
        Box::new(LensProvider::new(cfg.lens_api_token.clone())),
    ]
}
