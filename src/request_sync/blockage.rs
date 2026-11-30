//! Why a queued write is not being delivered. Writes go in order; a write the server rejects for
//! good is set aside, and only later writes to the same record wait for it.
use super::{Scope, retry, state};
use crate::api::Api;
use crate::request_outbox::{self, PendingRequest, hold};
use serde_json::{Value, json};

pub struct Blockage {
    /// The set-aside write this one waits for, or else the oldest write ahead of it in line.
    pub request: PendingRequest,
    pub ahead: usize,
    /// The server's answer when it rejected `request` for good.
    pub rejection: Option<String>,
}

fn short(id: &str) -> String {
    id.replace('-', "").chars().take(8).collect()
}

/// What to do about a write the server will not accept as it is.
pub fn repair(request: &PendingRequest) -> String {
    let id = short(&request.id);
    let rebase = if request_outbox::rebase::base_field(request).is_some() {
        format!(
            "If its base revision is outdated, read the current record and run cj outbox rebase {id} --base VERSION. "
        )
    } else {
        String::new()
    };
    format!(
        "Inspect it with cj outbox list --body. {rebase}To discard only that write, run cj outbox drop {id}. Then run cj sync."
    )
}

/// The write a failure that concerns every write stopped at, while it is still first in line.
pub fn rejected(scope: &Scope) -> Option<(PendingRequest, String)> {
    let saved = state::load(scope).ok()?;
    let request = scope.deliverable_writes().ok()?.into_iter().next()?;
    (saved.blocked_request.as_deref() == Some(request.id.as_str()))
        .then(|| (request, saved.last_error.unwrap_or_default()))
}

/// The set-aside writes of a scope, each with the number of writes waiting behind it.
pub fn set_aside(scope: &Scope) -> Vec<(PendingRequest, usize)> {
    let writes = scope.writes().unwrap_or_default();
    writes
        .iter()
        .filter(|request| request.set_aside.is_some())
        .map(|root| {
            let waiting = (0..writes.len())
                .filter(|index| writes[*index].set_aside.is_none())
                .filter(|index| hold::blocker(&writes, *index).is_some_and(|by| by.id == root.id))
                .count();
            (root.clone(), waiting)
        })
        .collect()
}

pub fn describe(request: &PendingRequest) -> Value {
    json!({"request_id": request.id, "method": request.method, "path": request.path,
        "error": request.set_aside.as_ref().map(|aside| &aside.error), "repair": repair(request)})
}

/// Where the write just queued stands: behind a set-aside write to the same record, or behind
/// the writes still in line ahead of it.
pub fn ahead_of(api: &Api, tenant: &str, queued_id: &str) -> Option<Blockage> {
    let scope = Scope::new(api, tenant);
    let writes = scope.writes().ok()?;
    let index = writes.iter().position(|request| request.id == queued_id)?;
    if let Some(root) = hold::blocker(&writes, index) {
        return Some(Blockage {
            rejection: root
                .set_aside
                .as_ref()
                .map(|aside| aside.error.chars().take(300).collect()),
            request: root.clone(),
            ahead: index,
        });
    }
    let line = hold::deliverable(&writes[..index]);
    let first = (*line.first()?).clone();
    let rejection = rejected(&scope)
        .filter(|(rejected, _)| rejected.id == first.id)
        .map(|(_, error)| error.chars().take(300).collect());
    Some(Blockage {
        request: first,
        ahead: line.len(),
        rejection,
    })
}

impl Blockage {
    pub fn json(&self) -> Value {
        json!({"request_id": self.request.id, "method": self.request.method,
            "path": self.request.path, "ahead": self.ahead, "rejected": self.rejection.is_some(),
            "set_aside": self.request.set_aside.is_some(), "error": self.rejection,
            "repair": self.rejection.as_ref().map(|_| repair(&self.request))})
    }

    /// Replaces the usual "retries when online" advice when delivery is stuck.
    pub fn text(&self) -> Option<String> {
        let error = self.rejection.as_ref()?;
        let reason = if self.request.set_aside.is_some() {
            "it changes the same record as an earlier queued write the server rejected"
        } else {
            "the server rejected an earlier queued write"
        };
        Some(format!(
            "It is not being delivered: {reason}, {} ({} {}). Server answer: {error}. {}",
            short(&self.request.id),
            self.request.method,
            self.request.path,
            repair(&self.request)
        ))
    }
}

/// Adds the repair steps to an explicit sync stopped by a failure that concerns every write.
pub fn explain(api: &Api, error: anyhow::Error) -> anyhow::Error {
    if retry::retry_delay(&error, 0, "").is_some() {
        return error;
    }
    let blocking = request_outbox::entries().ok().and_then(|entries| {
        entries
            .into_iter()
            .map(|(_, request)| request)
            .find(|request| request.server == api.server() && request.set_aside.is_none())
    });
    match blocking {
        Some(request) => error.context(format!(
            "the outbox is blocked by write {}. {}",
            short(&request.id),
            repair(&request)
        )),
        None => error,
    }
}

/// Makes an explicit sync fail visibly when it delivered everything but set-aside writes.
pub fn unresolved(set_aside: &[PendingRequest], held: usize) -> Option<anyhow::Error> {
    let first = set_aside.first()?;
    Some(anyhow::anyhow!(
        "{} queued write(s) were set aside because the server rejected them, and {held} later write(s) to the same records wait behind them; every other write was delivered. First: write {} ({} {}): {}. {}",
        set_aside.len(),
        short(&first.id),
        first.method,
        first.path,
        first
            .set_aside
            .as_ref()
            .map_or("", |aside| aside.error.as_str()),
        repair(first)
    ))
}
