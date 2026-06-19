//! SerpAPI Google Patents — best coverage (Google Patents + Scholar), requires SERPAPI_API_KEY.
//! API: https://serpapi.com/search?engine=google_patents&q=...&api_key=...

use super::{arr, client, first_str, str_field};
use crate::{PatentHit, PatentProvider, PatentProviderId, PatentQuery, PatentResponse, Result};
use serde_json::Value;

pub struct SerpApiPatentsProvider {
    client: reqwest::Client,
    api_key: Option<String>,
    base_url: String,
}

impl SerpApiPatentsProvider {
    pub fn new(api_key: Option<String>) -> Self {
        Self {
            client: client(),
            api_key,
            base_url: "https://serpapi.com/search".into(),
        }
    }

    /// Pure parser for the SerpAPI google_patents `{"organic_results":[...]}` response shape.
    pub fn parse_fixture(value: &Value) -> Result<Vec<PatentHit>> {
        let mut hits = Vec::new();
        for r in arr(value, "organic_results") {
            let patent_id = first_str(r, &["patent_id", "publication_number"]).unwrap_or_default();
            if patent_id.is_empty() {
                continue;
            }
            let url = str_field(r, "patent_link")
                .or_else(|| str_field(r, "link"))
                .unwrap_or_else(|| format!("https://patents.google.com/{patent_id}"));
            let inventors = arr(r, "inventors")
                .iter()
                .filter_map(|i| i.as_str().map(|s| s.to_string()))
                .collect();
            hits.push(PatentHit {
                provider: PatentProviderId::SerpapiPatents,
                title: str_field(r, "title").unwrap_or_else(|| "(untitled)".into()),
                snippet: str_field(r, "snippet"),
                assignee: first_str(r, &["assignee", "assignees"]),
                filing_date: str_field(r, "filing_date"),
                publication_date: str_field(r, "publication_date")
                    .or_else(|| str_field(r, "grant_date")),
                country: str_field(r, "country_status").or_else(|| str_field(r, "country")),
                cpc: Vec::new(),
                inventors,
                url,
                patent_id,
            });
        }
        Ok(hits)
    }
}

#[async_trait::async_trait]
impl PatentProvider for SerpApiPatentsProvider {
    fn id(&self) -> PatentProviderId {
        PatentProviderId::SerpapiPatents
    }
    fn requires_credentials(&self) -> bool {
        true
    }
    fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    async fn search(&self, query: &PatentQuery) -> Result<PatentResponse> {
        let Some(key) = self.api_key.as_deref() else {
            return Ok(PatentResponse::skip(
                self.id(),
                &query.query,
                "SERPAPI_API_KEY not set",
            ));
        };
        let resp = self
            .client
            .get(&self.base_url)
            .query(&[
                ("engine", "google_patents"),
                ("q", query.query.as_str()),
                ("num", &query.max_results.min(100).to_string()),
                ("api_key", key),
            ])
            .send()
            .await?;
        let value: Value = resp.json().await?;
        let hits = Self::parse_fixture(&value)?;
        Ok(PatentResponse {
            provider: self.id(),
            query: query.query.clone(),
            source: "live".into(),
            hits,
            receipt: None,
        })
    }
}
