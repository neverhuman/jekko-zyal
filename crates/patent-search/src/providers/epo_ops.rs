//! EPO Open Patent Services (OPS) — worldwide coverage, free tier, OAuth2 client-credentials
//! (EPO_OPS_KEY + EPO_OPS_SECRET). Biblio-search returns publication references; titles need a follow-up
//! biblio retrieval, so hits here carry the normalised publication id + Espacenet link.
//! API: token at https://ops.epo.org/3.2/auth/accesstoken ; search at .../rest-services/published-data/search

use super::{arr, client, str_field};
use crate::{PatentHit, PatentProvider, PatentProviderId, PatentQuery, PatentResponse, Result};
use serde_json::Value;

pub struct EpoOpsProvider {
    client: reqwest::Client,
    key: Option<String>,
    secret: Option<String>,
    token_url: String,
    search_url: String,
}

impl EpoOpsProvider {
    pub fn new(key: Option<String>, secret: Option<String>) -> Self {
        Self {
            client: client(),
            key,
            secret,
            token_url: "https://ops.epo.org/3.2/auth/accesstoken".into(),
            search_url: "https://ops.epo.org/3.2/rest-services/published-data/search".into(),
        }
    }

    /// EPO JSON-from-XML uses `{"$": "text"}` text nodes; pull the text out.
    fn text(v: &Value) -> Option<String> {
        v.get("$")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Pure parser for the OPS biblio-search JSON projection (publication references under
    /// ops:world-patent-data -> ops:biblio-search -> ops:search-result -> ops:publication-reference).
    pub fn parse_fixture(value: &Value) -> Result<Vec<PatentHit>> {
        let refs = value
            .get("ops:world-patent-data")
            .and_then(|v| v.get("ops:biblio-search"))
            .and_then(|v| v.get("ops:search-result"))
            .map(|v| arr(v, "ops:publication-reference"))
            .unwrap_or(&[]);

        let mut hits = Vec::new();
        for r in refs {
            let doc = r.get("document-id").unwrap_or(&Value::Null);
            let country = doc.get("country").and_then(Self::text);
            let number = doc.get("doc-number").and_then(Self::text);
            let kind = doc.get("kind").and_then(Self::text).unwrap_or_default();
            let Some(number) = number else { continue };
            let cc = country.clone().unwrap_or_default();
            let patent_id = format!("{cc}{number}{kind}");
            // Espacenet deep-link (advanced search by publication number).
            let url = format!("https://worldwide.espacenet.com/patent/search?q=pn%3D{cc}{number}");
            hits.push(PatentHit {
                provider: PatentProviderId::EpoOps,
                title: str_field(r, "invention-title")
                    .unwrap_or_else(|| format!("EPO {patent_id} (retrieve biblio for title)")),
                snippet: None,
                assignee: None,
                inventors: Vec::new(),
                filing_date: None,
                publication_date: None,
                cpc: Vec::new(),
                country,
                url,
                patent_id,
            });
        }
        Ok(hits)
    }

    async fn access_token(&self, key: &str, secret: &str) -> Result<String> {
        let resp = self
            .client
            .post(&self.token_url)
            .basic_auth(key, Some(secret))
            .form(&[("grant_type", "client_credentials")])
            .send()
            .await?;
        let v: Value = resp.json().await?;
        v.get("access_token")
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .ok_or_else(|| crate::PatentError::InvalidResponse("EPO OPS: no access_token".into()))
    }
}

#[async_trait::async_trait]
impl PatentProvider for EpoOpsProvider {
    fn id(&self) -> PatentProviderId {
        PatentProviderId::EpoOps
    }
    fn requires_credentials(&self) -> bool {
        true
    }
    fn is_configured(&self) -> bool {
        self.key.is_some() && self.secret.is_some()
    }

    async fn search(&self, query: &PatentQuery) -> Result<PatentResponse> {
        let (Some(key), Some(secret)) = (self.key.as_deref(), self.secret.as_deref()) else {
            return Ok(PatentResponse::skip(
                self.id(),
                &query.query,
                "EPO_OPS_KEY / EPO_OPS_SECRET not set",
            ));
        };
        let token = self.access_token(key, secret).await?;
        let range = format!("1-{}", query.max_results.min(100));
        let resp = self
            .client
            .get(&self.search_url)
            .bearer_auth(token)
            .header("Accept", "application/json")
            .query(&[("q", query.query.as_str()), ("Range", range.as_str())])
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
