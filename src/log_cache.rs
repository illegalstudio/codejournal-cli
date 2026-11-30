//! Recent work logs kept for offline reads, so a log the brief lists stays readable when the
//! server cannot be reached later in the session.
use crate::{api::Api, api_cache};
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::time::Duration;

const KEPT: usize = 50;

fn key(tenant: &str) -> String {
    format!("/local-logs/{tenant}")
}

/// Keeps the bodies of the logs a fresh brief lists. When some are not kept yet, one list
/// request fetches them, and the brief waits for it at most two seconds.
pub fn keep_listed(api: &Api, project_base: &str, brief: &Value) {
    let tenant = project_base.split('/').nth(4).unwrap_or("").to_owned();
    let listed = brief["logs"].as_array().map_or(0, Vec::len);
    let missing = brief["logs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|log| log["id"].as_str())
        .any(|id| find(api, &tenant, id).is_none());
    if api.offline() || !missing {
        return;
    }
    let (sender, receiver) = channel();
    let fetcher = api.clone();
    let path = format!("{project_base}/logs?limit={}", listed.clamp(1, 20));
    std::thread::spawn(move || {
        if let Ok(result) = fetcher.get_fresh(&path) {
            let _ = sender.send(result);
        }
    });
    if let Ok(result) = receiver.recv_timeout(Duration::from_secs(2)) {
        remember(
            api,
            &tenant,
            result["logs"].as_array().map_or(&[][..], Vec::as_slice),
        );
    }
}

/// Merges logs that carry a body into the kept copies, newest first.
pub fn remember(api: &Api, tenant: &str, logs: &[Value]) {
    let mut kept = api_cache::read(api.server(), &api.token, &key(tenant))
        .ok()
        .and_then(|value| value["logs"].as_array().cloned())
        .unwrap_or_default();
    for log in logs
        .iter()
        .filter(|log| log["body"].is_string() && log["id"].is_string())
    {
        kept.retain(|item| item["id"] != log["id"]);
        kept.push(log.clone());
    }
    kept.sort_by(|left, right| {
        right["created_at"]
            .as_str()
            .cmp(&left["created_at"].as_str())
    });
    kept.truncate(KEPT);
    let _ = api_cache::write(
        api.server(),
        &api.token,
        &key(tenant),
        &json!({"logs": kept}),
    );
}

/// The kept log whose ID is `id` or starts with it, when exactly one matches.
pub fn find(api: &Api, tenant: &str, id: &str) -> Option<Value> {
    let wanted = id.replace('-', "").to_ascii_lowercase();
    let kept = api_cache::read(api.server(), &api.token, &key(tenant)).ok()?;
    let matches = kept["logs"]
        .as_array()?
        .iter()
        .filter(|log| {
            log["id"]
                .as_str()
                .is_some_and(|full| full.replace('-', "").starts_with(&wanted))
        })
        .collect::<Vec<_>>();
    (wanted.len() >= 8 && matches.len() == 1).then(|| matches[0].clone())
}
