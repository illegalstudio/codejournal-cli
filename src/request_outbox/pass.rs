//! One ordered delivery pass over the queued writes.
use super::{PendingRequest, delivery, entries, hold, persist};
use crate::api::{Api, response_error::ResponseError};
use crate::request_age;
use anyhow::Result;
use fs2::FileExt;
use std::path::Path;

/// What one delivery pass did.
#[derive(Default)]
pub struct Flushed {
    pub sent: usize,
    /// Deliveries tried in this pass, including writes the server rejected for good.
    pub attempted: usize,
    /// Writes the server rejected for good, which wait for a person to repair them.
    pub set_aside: Vec<PendingRequest>,
    /// Writes waiting behind a set-aside write to the same record.
    pub held: usize,
}

/// Delivers queued writes in order. A write the server rejects for good is set aside, and only
/// later writes to the same record wait for it. The automatic worker (`scope`) skips writes set
/// aside earlier; an explicit `cj sync` tries them once more.
pub fn flush(api: &Api, scope: Option<(&str, &str)>, limit: usize) -> Result<Flushed> {
    let lock = delivery::delivery_lock()?;
    let mut flushed = Flushed::default();
    if lock.try_lock_exclusive().is_err() {
        return Ok(flushed);
    }
    let mut holds = hold::Holds::default();
    for (path, request) in entries()? {
        if request.server != api.server()
            || scope.is_some_and(|(tenant, origin)| {
                !delivery::matches(&request, api.server(), tenant, origin)
            })
        {
            continue;
        }
        if holds.covers(&request) {
            holds.add(&request);
            flushed.held += 1;
            continue;
        }
        if request.set_aside.is_some() && scope.is_some() {
            holds.add(&request);
            flushed.set_aside.push(request);
            continue;
        }
        if flushed.attempted == limit {
            break;
        }
        flushed.attempted += 1;
        match delivery::deliver(api, &path, &request, scope.is_some()) {
            Ok(()) => flushed.sent += 1,
            Err(error) if rejected_for_good(&error) => {
                let marked = set_aside(&path, &request, &error)?;
                holds.add(&marked);
                flushed.set_aside.push(marked);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(flushed)
}

/// A rejection that concerns this write alone. Authentication, upgrades and rate limits concern
/// every write, and answers that did not come from the API are outages that get retried.
pub fn rejected_for_good(error: &anyhow::Error) -> bool {
    if let Some(response) = ResponseError::answer(error) {
        return response.status.is_client_error()
            && ![401, 403, 408, 426, 429].contains(&response.status.as_u16());
    }
    error
        .downcast_ref::<request_age::OutsideRetryWindow>()
        .is_some()
}

pub(super) fn set_aside(
    path: &Path,
    request: &PendingRequest,
    error: &anyhow::Error,
) -> Result<PendingRequest> {
    let mut marked = request.clone();
    marked.retry_at = None;
    marked.set_aside = Some(hold::SetAside {
        at: request_age::now(),
        error: crate::secret_redaction::text(&format!("{error:#}"))
            .0
            .chars()
            .take(600)
            .collect(),
    });
    persist(path, &marked)?;
    Ok(marked)
}
