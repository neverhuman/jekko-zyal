//! USPTO PatentsView — free, no API key. The default patent backend.
//! API: https://search.patentsview.org/api/v1/patent/ (query DSL via `q` + `f` params).

use super::{arr, client, first_str, str_field};
use crate::{PatentHit, PatentProvider, PatentProviderId, PatentQuery, PatentResponse, Result};
use serde_json::{json, Value};

pub struct PatentsViewProvider {
    client: reqwest::Client,
    base_url: String,
}

impl PatentsViewProvider {
    pub fn new() -> Self {
        Self {
            client: client(),
            base_url: "https://search.patentsview.org/api/v1/patent/".into(),
        }
    }

    /// Pure parser for the PatentsView `{"patents":[...]}` response shape.
    pub fn parse_fixture(value: &Value) -> Result<Vec<PatentHit>> {
        let mut hits = Vec::new();
        for p in arr(value, "patents") {
            let patent_id = first_str(p, &["patent_id", "patent_number"]).unwrap_or_default();
            if patent_id.is_empty() {
                continue;
            }
            let assignee = arr(p, "assignees").first().and_then(|a| {
                first_str(
                    a,
                    &["assignee_organization", "assignee_individual_name_last"],
                )
            });
            let inventors = arr(p, "inventors")
                .iter()
                .filter_map(|i| first_str(i, &["inventor_name_last", "inventor_name_first"]))
                .collect();
            let cpc = arr(p, "cpcs")
                .iter()
                .filter_map(|c| first_str(c, &["cpc_group_id", "cpc_subgroup_id"]))
                .collect();
            hits.push(PatentHit {
                provider: PatentProviderId::PatentsView,
                url: format!("https://patents.google.com/patent/US{patent_id}"),
                title: str_field(p, "patent_title").unwrap_or_else(|| "(untitled)".into()),
                snippet: str_field(p, "patent_abstract"),
                publication_date: str_field(p, "patent_date"),
                filing_date: str_field(p, "patent_earliest_application_date"),
                country: Some("US".into()),
                assignee,
                inventors,
                cpc,
                patent_id,
            });
        }
        Ok(hits)
    }
}

impl Default for PatentsViewProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl PatentProvider for PatentsViewProvider {
    fn id(&self) -> PatentProviderId {
        PatentProviderId::PatentsView
    }
    fn requires_credentials(&self) -> bool {
        false
    }
    fn is_configured(&self) -> bool {
        true
    }

    async fn search(&self, query: &PatentQuery) -> Result<PatentResponse> {
        let q = json!({ "_text_any": { "patent_title": query.query } });
        let f = json!([
            "patent_id",
            "patent_title",
            "patent_abstract",
            "patent_date",
            "assignees.assignee_organization",
            "cpcs.cpc_group_id"
        ]);
        let o = json!({ "size": query.max_results.min(100) });
        let resp = self
            .client
            .get(&self.base_url)
            .query(&[
                ("q", q.to_string()),
                ("f", f.to_string()),
                ("o", o.to_string()),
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
