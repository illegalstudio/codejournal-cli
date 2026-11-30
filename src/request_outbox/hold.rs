//! Which queued writes must wait for a write the server rejected for good. Order matters only
//! between writes to the same record, so independent writes keep flowing past a rejected one.
use super::PendingRequest;
use serde::{Deserialize, Serialize};

/// Why delivery stopped trying a write until it is rebased, retried or dropped by hand.
#[derive(Clone, Serialize, Deserialize)]
pub struct SetAside {
    pub at: u64,
    pub error: String,
}

/// The records of set-aside writes and of the writes waiting behind them.
#[derive(Default)]
pub struct Holds(Vec<String>);

impl Holds {
    /// Whether `request` touches a record that an earlier, undelivered write changes.
    pub fn covers(&self, request: &PendingRequest) -> bool {
        touched(request)
            .iter()
            .any(|record| self.0.iter().any(|held| same(held, record)))
    }

    pub fn add(&mut self, request: &PendingRequest) {
        self.0.extend(changed(request));
    }
}

/// Splits the queued writes of one scope, oldest first, into those delivery would try now
/// and those it leaves alone (set aside, or waiting behind a set-aside write).
pub fn deliverable(writes: &[PendingRequest]) -> Vec<&PendingRequest> {
    let mut holds = Holds::default();
    let mut result = Vec::new();
    for request in writes {
        if request.set_aside.is_some() || holds.covers(request) {
            holds.add(request);
        } else {
            result.push(request);
        }
    }
    result
}

/// The set-aside write that `writes[index]` waits for, if any.
pub fn blocker(writes: &[PendingRequest], index: usize) -> Option<&PendingRequest> {
    let earlier = writes.get(..index)?;
    earlier
        .iter()
        .enumerate()
        .filter(|(_, request)| request.set_aside.is_some())
        .find_map(|(start, root)| {
            let mut holds = Holds::default();
            holds.add(root);
            for request in &earlier[start + 1..] {
                if holds.covers(request) {
                    holds.add(request);
                }
            }
            holds.covers(&writes[index]).then_some(root)
        })
}

/// The earlier write that must go before `writes[index]`: one still in the normal queue, or the
/// set-aside write it depends on.
pub fn waits_for(writes: &[PendingRequest], index: usize) -> Option<&PendingRequest> {
    deliverable(writes.get(..index)?)
        .first()
        .copied()
        .or_else(|| blocker(writes, index))
}

/// The tenant and the path segments after it.
fn segments(request: &PendingRequest) -> Option<Vec<&str>> {
    let path = request.path.split('?').next()?;
    Some(path.strip_prefix("/api/v1/tenants/")?.split('/').collect())
}

/// `tenant/collection/id` for each record a path goes through.
fn records(parts: &[&str]) -> Vec<String> {
    parts[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[collection, id]| format!("{}/{collection}/{id}", parts[0]))
        .collect()
}

/// The record a write changes or creates, which later writes may depend on.
fn changed(request: &PendingRequest) -> Option<String> {
    let parts = segments(request)?;
    if parts.len() % 2 == 1 {
        return records(&parts).pop();
    }
    if request.method != "POST" {
        // A setting stored at a collection endpoint, such as project rules.
        return Some(parts.join("/"));
    }
    let body = request.body.as_ref();
    let reserved = body.and_then(|body| body["id"].as_str()).or_else(|| {
        (parts.len() == 2 && parts[1] == "projects")
            .then(|| body.and_then(|body| body["slug"].as_str()))
            .flatten()
    });
    if let Some(id) = reserved {
        return Some(format!("{}/{}/{id}", parts[0], parts[parts.len() - 1]));
    }
    // Adding to a record's list (plan steps) changes that record; creating inside a project does not.
    records(&parts)
        .pop()
        .filter(|record| record.split('/').nth(1) != Some("projects"))
}

/// Every record a write depends on: those its path goes through and the one it changes.
fn touched(request: &PendingRequest) -> Vec<String> {
    let mut list = segments(request)
        .map(|parts| records(&parts))
        .unwrap_or_default();
    list.extend(changed(request));
    list
}

/// Records match when their collections agree and one identifier is the other or a prefix of
/// it, since commands accept both full UUIDs and short prefixes.
fn same(left: &str, right: &str) -> bool {
    let (Some((left_base, left_id)), Some((right_base, right_id))) =
        (left.rsplit_once('/'), right.rsplit_once('/'))
    else {
        return left == right;
    };
    let normal = |id: &str| id.replace('-', "").to_ascii_lowercase();
    let (left_id, right_id) = (normal(left_id), normal(right_id));
    let hex = |id: &str| id.len() >= 8 && id.bytes().all(|byte| byte.is_ascii_hexdigit());
    left_base == right_base
        && (left_id == right_id
            || (hex(&left_id)
                && hex(&right_id)
                && (left_id.starts_with(&right_id) || right_id.starts_with(&left_id))))
}

#[cfg(test)]
mod tests;
