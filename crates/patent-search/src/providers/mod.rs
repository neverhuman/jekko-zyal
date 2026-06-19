//! Patent provider implementations. Each module exposes a pure `parse_fixture(&Value) -> Result<Vec<PatentHit>>`
//! (unit-tested offline) and an async `search` that fetches then delegates to it.

use reqwest::Client;
use serde_json::Value;

pub mod epo_ops;
pub mod lens;
pub mod patentsview;
pub mod serpapi_patents;

/// Shared HTTP client with a stable UA. rustls, gzip — same posture as agent-search.
pub(crate) fn client() -> Client {
    Client::builder()
        .user_agent("patent-search/0.1 (+jekko-zyal)")
        .gzip(true)
        .build()
        .expect("reqwest client")
}

/// Read a trimmed, non-empty string field.
pub(crate) fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// First non-empty string among several candidate keys.
pub(crate) fn first_str(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| str_field(v, k))
}

/// A JSON array at `v[key]`, or empty.
pub(crate) fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}
