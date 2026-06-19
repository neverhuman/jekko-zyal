//! Offline parser tests — no network. Each provider's pure `parse_fixture` is exercised against a recorded
//! response so the crate stays green in CI without credentials.

use patent_search::providers::{
    epo_ops::EpoOpsProvider, lens::LensProvider, patentsview::PatentsViewProvider,
    serpapi_patents::SerpApiPatentsProvider,
};
use patent_search::{all_providers, PatentProviderId, PatentQuery, PatentSearchConfig};
use serde_json::Value;
use std::str::FromStr;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn patentsview_parses() {
    let hits = PatentsViewProvider::parse_fixture(&fixture("patentsview")).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].provider, PatentProviderId::PatentsView);
    assert_eq!(hits[0].patent_id, "10550215");
    assert!(hits[0].title.contains("polyaramid"));
    assert_eq!(
        hits[0].assignee.as_deref(),
        Some("Massachusetts Institute of Technology")
    );
    assert_eq!(hits[0].cpc, vec!["C08G".to_string()]);
    assert_eq!(hits[0].country.as_deref(), Some("US"));
}

#[test]
fn serpapi_parses() {
    let hits = SerpApiPatentsProvider::parse_fixture(&fixture("serpapi_patents")).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].provider, PatentProviderId::SerpapiPatents);
    assert!(hits[0].patent_id.starts_with("patent/US"));
    assert_eq!(hits[0].publication_date.as_deref(), Some("2020-02-04"));
    assert!(hits[0].url.contains("patents.google.com"));
}

#[test]
fn lens_parses() {
    let hits = LensProvider::parse_fixture(&fixture("lens")).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].provider, PatentProviderId::Lens);
    assert_eq!(hits[0].title, "Two-dimensional polyaramid material");
    assert_eq!(
        hits[0].assignee.as_deref(),
        Some("Massachusetts Institute of Technology")
    );
    assert_eq!(hits[0].cpc, vec!["C08G73/00".to_string()]);
    assert!(hits[0].url.contains("lens.org"));
}

#[test]
fn epo_ops_parses() {
    let hits = EpoOpsProvider::parse_fixture(&fixture("epo_ops")).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].provider, PatentProviderId::EpoOps);
    assert_eq!(hits[0].patent_id, "EP3000000A1");
    assert_eq!(hits[0].country.as_deref(), Some("EP"));
    assert!(hits[0].url.contains("espacenet.com"));
    assert_eq!(hits[1].patent_id, "WO2019123456A1");
}

#[test]
fn provider_ids_roundtrip_and_match_zyal_tokens() {
    for id in PatentProviderId::all() {
        assert_eq!(PatentProviderId::from_str(id.as_str()).unwrap(), id);
    }
    // these tokens must match the ZYAL research provider_policy.allow list
    assert_eq!(PatentProviderId::PatentsView.as_str(), "patentsview");
    assert_eq!(PatentProviderId::EpoOps.as_str(), "epo_ops");
    assert_eq!(PatentProviderId::SerpapiPatents.as_str(), "serpapi_patents");
    assert_eq!(PatentProviderId::Lens.as_str(), "lens");
}

#[tokio::test]
async fn unconfigured_providers_skip_with_receipt_not_error() {
    // With no env credentials, the credentialed providers must skip gracefully (offline/CI safe).
    let cfg = PatentSearchConfig::default();
    let q = PatentQuery::new("2d polyaramid");
    for p in all_providers(&cfg) {
        if p.requires_credentials() && !p.is_configured() {
            let resp = p.search(&q).await.unwrap();
            assert_eq!(resp.source, "skip_with_receipt");
            assert!(resp.receipt.is_some());
            assert!(resp.hits.is_empty());
        }
    }
}
