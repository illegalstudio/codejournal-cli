//! The revision of each plan or doc last shown on this machine, so a body replacement built from
//! a cached copy cannot silently drop a newer revision.
use crate::{api::Api, api_cache};
use anyhow::{Result, bail};
use serde_json::{Value, json};

fn key(tenant: &str) -> String {
    format!("/local-shown/{tenant}")
}

fn normal(id: &str) -> String {
    id.replace('-', "").to_ascii_lowercase()
}

/// Records what a show returned: its revision, and whether it came from the cache.
pub fn remember(api: &Api, tenant: &str, item: &Value, cached: bool) {
    let (Some(id), Some(revision)) = (item["id"].as_str(), item["revision"].as_u64()) else {
        return;
    };
    let mut shown =
        api_cache::read(api.server(), &api.token, &key(tenant)).unwrap_or_else(|_| json!({}));
    if !shown.is_object() {
        shown = json!({});
    }
    shown[normal(id)] = json!({"revision": revision, "cached": cached});
    let _ = api_cache::write(api.server(), &api.token, &key(tenant), &shown);
}

/// Refuses to replace a body with `--base` newer than the cached copy last shown, since that body
/// was most likely written from the older revision.
pub fn check(api: &Api, tenant: &str, noun: &str, id: &str, base: u32) -> Result<()> {
    let Ok(shown) = api_cache::read(api.server(), &api.token, &key(tenant)) else {
        return Ok(());
    };
    let wanted = normal(id);
    let matches = shown
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(full, _)| full.starts_with(&wanted))
        .map(|(_, record)| record)
        .collect::<Vec<_>>();
    if let [record] = matches.as_slice()
        && record["cached"] == true
        && let Some(revision) = record["revision"]
            .as_u64()
            .filter(|revision| *revision < u64::from(base))
    {
        bail!(
            "the last cj {noun} show of {id} was a cached copy of revision {revision}, older than --base {base}, so this body may drop the changes made since. Read it again with cj {noun} show {id} --fresh and rebuild the body, or pass --base {revision} if the body really comes from that revision"
        );
    }
    Ok(())
}
