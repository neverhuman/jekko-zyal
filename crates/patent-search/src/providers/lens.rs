//! Lens.org — scholarly + patent linkage, requires LENS_API_TOKEN (Bearer).
//! API: POST https://api.lens.org/patent/search  with a JSON body; results under `data[]`.

use super::{arr, client, str_field};
use crate::{PatentHit, PatentProvider, PatentProviderId, PatentQuery, PatentResponse, Result};
use serde_json::{json, Value};

pub struct LensProvider {
    client: reqwest::Client,
    token: Option<String>,
    base_url: String,
}

impl LensProvider {
    pub fn new(token: Option<String>) -> Self {
        Self {
            client: client(),
            token,
            base_url: "https://api.lens.org/patent/search".into(),
        }
    }

    /// Pure parser for the Lens.org `{"data":[{"lens_id":..,"biblio":{..}}]}` response shape.
    pub fn parse_fixture(value: &Value) -> Result<Vec<PatentHit>> {
        let mut hits = Vec::new();
        for d in arr(value, "data") {
            let patent_id = str_field(d, "lens_id")
                .or_else(|| str_field(d, "doc_key"))
                .unwrap_or_default();
            if patent_id.is_empty() {
                continue;
            }
            let biblio = d.get("biblio").unwrap_or(&Value::Null);
            let title = arr(biblio, "invention_title")
                .first()
                .and_then(|t| str_field(t, "text"))
                .unwrap_or_else(|| "(untitled)".into());
            let assignee = biblio
                .get("parties")
                .map(|p| arr(p, "applicants"))
                .and_then(|a| a.first().and_then(|x| str_field(x, "name")));
            let publication_date = biblio
                .get("publication_reference")
                .and_then(|r| str_field(r, "date"));
            let country = biblio
                .get("publication_reference")
                .and_then(|r| str_field(r, "jurisdiction"));
            let cpc = biblio
                .get("classifications_cpc")
                .map(|c| arr(c, "classifications"))
                .map(|a| a.iter().filter_map(|x| str_field(x, "symbol")).collect())
                .unwrap_or_default();
            hits.push(PatentHit {
                provider: PatentProviderId::Lens,
                url: format!("https://www.lens.org/lens/patent/{patent_id}"),
                snippet: str_field(d, "abstract"),
                filing_date: None,
                inventors: Vec::new(),
                publication_date,
                country,
                assignee,
                cpc,
                title,
                patent_id,
            });
        }
        Ok(hits)
    }
}

#[async_trait::async_trait]
impl PatentProvider for LensProvider {
    fn id(&self) -> PatentProviderId {
        PatentProviderId::Lens
    }
    fn requires_credentials(&self) -> bool {
        true
    }
    fn is_configured(&self) -> bool {
        self.token.is_some()
    }

    async fn search(&self, query: &PatentQuery) -> Result<PatentResponse> {
        let Some(token) = self.token.as_deref() else {
            return Ok(PatentResponse::skip(
                self.id(),
                &query.query,
                "LENS_API_TOKEN not set",
            ));
        };
        let body = json!({
            "query": { "match": { "full_text": query.query } },
            "size": query.max_results.min(100),
            "include": ["lens_id", "biblio", "abstract"]
        });
        let resp = self
            .client
            .post(&self.base_url)
            .bearer_auth(token)
            .json(&body)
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
