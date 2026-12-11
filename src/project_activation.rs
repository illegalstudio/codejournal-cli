//! Whether Code Journal records anything for the current Git checkout. Projects exist on the
//! server only once the user activates them (or an earlier client registered them), so a
//! checkout either resolves to a project (active or paused, which its brief reports), was
//! declined on this machine, or is new. Nothing here creates a project.

use crate::api::{Api, response_error::ResponseError};
use crate::checkout_identity::{self, Checkout};
use crate::{api_cache, attribution, config::Config, project_bootstrap, project_decline};
use anyhow::Result;
use serde_json::json;
use std::time::Duration;

pub enum Activation {
    /// The checkout has a project, active or paused.
    Registered,
    Declined,
    New,
    /// Offline without a cached identity, signed out, or the server did not answer.
    Unknown,
}

pub const NOT_ACTIVE: &str = "Code Journal is not active for this repository, so nothing is recorded. Ask the user whether to turn it on here: if they agree, run cj project activate; if they decline, run cj project deactivate so agents stop asking on this machine.";
pub const DECLINED: &str = "Code Journal is turned off for this repository on this machine, so nothing is recorded. Run cj project activate only if the user asks to turn it on.";

pub fn of_checkout(api: &Api, tenant: &str, checkout: &Checkout) -> Activation {
    if cached(api, tenant, checkout).is_some() {
        return Activation::Registered;
    }
    // An activation on another machine creates the project, which outranks a local decline;
    // without an answer from the server the local decline still holds.
    let found = if api.offline() {
        None
    } else {
        lookup(api, tenant, checkout).ok()
    };
    match found {
        Some(Some(_)) => Activation::Registered,
        _ if project_decline::is_declined(api.server(), tenant, checkout) => Activation::Declined,
        Some(None) => Activation::New,
        None => Activation::Unknown,
    }
}

/// The current checkout's state for a session hook, which may wait at most three seconds.
pub fn for_hooks() -> Activation {
    let state = || {
        let config = Config::load().ok()?;
        let api = Api::with_timeout(
            &config.server,
            &config.token().ok()?,
            Duration::from_secs(3),
        )
        .ok()?;
        Some(of_checkout(
            &api,
            &config.tenant,
            &checkout_identity::current()?,
        ))
    };
    state().unwrap_or(Activation::Unknown)
}

fn cache_key(tenant: &str, checkout: &Checkout) -> String {
    project_bootstrap::cache_key(
        tenant,
        &checkout.root.to_string_lossy(),
        checkout.origin.as_deref(),
    )
}

pub fn cached(api: &Api, tenant: &str, checkout: &Checkout) -> Option<String> {
    let known = api_cache::read(api.server(), &api.token, &cache_key(tenant, checkout)).ok()?;
    crate::project_cache::canonical(api, tenant, known["slug"].as_str()?).ok()
}

/// Finds the checkout's project on the server without creating one, and caches its slug.
pub fn lookup(api: &Api, tenant: &str, checkout: &Checkout) -> Result<Option<String>> {
    let query = reqwest::Url::parse_with_params(
        "http://local/",
        &[
            ("remote_url", checkout.origin.as_deref().unwrap_or("")),
            ("host", attribution::host().as_str()),
            ("path", checkout.root.to_string_lossy().as_ref()),
        ],
    )?;
    let endpoint = format!(
        "/api/v1/tenants/{tenant}/projects/resolve?{}",
        query.query().unwrap_or("")
    );
    let found = match api.get(&endpoint) {
        Ok(found) => found,
        Err(error)
            if ResponseError::answer(&error)
                .is_some_and(|answer| answer.status == reqwest::StatusCode::NOT_FOUND) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let slug = found["project"]["slug"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("project resolver returned no slug"))?;
    api_cache::write(
        api.server(),
        &api.token,
        &cache_key(tenant, checkout),
        &json!({"slug": slug}),
    )?;
    Ok(Some(slug.to_owned()))
}

/// The notice a brief shows instead of project context when Code Journal is off here.
pub fn brief_notice(api: &Api, tenant: &str) -> Option<(&'static str, &'static str)> {
    let checkout = checkout_identity::current()?;
    match of_checkout(api, tenant, &checkout) {
        Activation::New => Some(("new", NOT_ACTIVE)),
        Activation::Declined => Some(("declined", DECLINED)),
        _ => None,
    }
}

/// Why a write from this checkout was refused: Code Journal was never turned on here.
pub fn refusal(api: &Api, tenant: &str, checkout: &Checkout) -> &'static str {
    if project_decline::is_declined(api.server(), tenant, checkout) {
        DECLINED
    } else {
        NOT_ACTIVE
    }
}
