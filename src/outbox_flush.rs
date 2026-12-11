mod identities;

use crate::api::Api;
use crate::outbox;
use anyhow::{Result, bail};
use fs2::FileExt;
use identities::{Identities, Project};
use serde_json::json;
use std::fs::{self, OpenOptions};

#[derive(Default)]
pub struct Delivery {
    pub sent: usize,
    pub expired: usize,
    /// Unbound events removed after their 48-hour recovery window.
    pub unbound_removed: usize,
    /// Why some events stay queued: the server rejected their checkout's project. Every other
    /// event was still delivered.
    pub rejection: Option<anyhow::Error>,
}

impl Delivery {
    /// Fails with the rejection that kept some events queued, if any.
    pub fn into_result(self) -> Result<()> {
        self.rejection.map_or(Ok(()), Err)
    }
}

pub fn run(api: &Api, tenant: &str) -> Result<Delivery> {
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .open(outbox::directory()?.join(".flush.lock"))?;
    if lock.try_lock_exclusive().is_err() {
        return Ok(Delivery::default());
    }
    let mut delivery = Delivery {
        unbound_removed: outbox::expiry::sweep()?,
        ..Delivery::default()
    };
    let origin = outbox::fingerprint(&api.server, tenant, &api.token);
    let mut identities = Identities::default();
    loop {
        let batch = outbox::entries()?
            .into_iter()
            .filter(|(path, event)| {
                event["origin"].as_str() == Some(origin.as_str()) && !identities.holds(path)
            })
            .take(100)
            .collect::<Vec<_>>();
        if batch.is_empty() {
            break;
        }
        let mut sendable = Vec::new();
        let mut events = Vec::new();
        for (path, original) in batch {
            let mut event = original.clone();
            crate::hook::delegation_timestamps::normalize(&mut event)?;
            if let Some(fields) = event.as_object_mut() {
                fields.remove("origin");
                fields.remove("origin_unavailable_reason");
            }
            if event["project_explicit"] != true
                && let Some(checkout) = event["checkout_path"]
                    .as_str()
                    .or_else(|| event["cwd"].as_str())
            {
                match identities.project(api, tenant, checkout)? {
                    Project::Resolved(slug) => {
                        event["project"] = json!(slug);
                        event["project_resolved"] = json!(slug.is_some());
                    }
                    Project::Held => {
                        identities.hold(path);
                        continue;
                    }
                    Project::Inactive => {
                        fs::remove_file(&path)?;
                        continue;
                    }
                }
            }
            events.push(event);
            sendable.push((path, original));
        }
        if events.is_empty() {
            continue;
        }
        let result = api.post_noqueue(
            &format!("/api/v1/tenants/{tenant}/client-events"),
            &json!({"events": events}),
        )?;
        let acknowledged = result["acknowledged"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("server did not acknowledge the batch"))?;
        let empty = Vec::new();
        let expired = result["expired"].as_array().unwrap_or(&empty);
        for (path, event) in sendable {
            if expired.contains(&event["id"]) && !acknowledged.contains(&event["id"]) {
                let id = event["id"].as_str().unwrap_or("unknown");
                eprintln!("Hook event {id} expired before delivery");
                fs::remove_file(path)?;
                delivery.expired += 1;
                continue;
            }
            if !acknowledged.iter().any(|id| id == &event["id"]) {
                bail!("server did not acknowledge event {}", event["id"]);
            }
            fs::remove_file(path)?;
            delivery.sent += 1;
        }
    }
    delivery.rejection = identities.rejection();
    Ok(delivery)
}
