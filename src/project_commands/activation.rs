//! `cj project activate` and `cj project deactivate`: turn Code Journal on or off for the
//! current repository. Activation creates the project on first use or resumes a paused one;
//! deactivation pauses an existing project on the server, or, for a repository that was never
//! activated, records the decline on this machine only.

use crate::checkout_identity::{self, Checkout};
use crate::{api::Api, output, project_activation, project_bootstrap, project_decline};
use anyhow::{Result, bail};
use serde_json::json;

pub fn activate(api: &Api, tenant: &str, explicit: Option<&str>, json_mode: bool) -> Result<()> {
    turn_on(api, tenant, explicit, json_mode).inspect(|()| refresh_session())
}

pub fn deactivate(api: &Api, tenant: &str, explicit: Option<&str>, json_mode: bool) -> Result<()> {
    turn_off(api, tenant, explicit, json_mode).inspect(|()| refresh_session())
}

/// The current agent session decides again whether it records, so the choice applies at once.
fn refresh_session() {
    if let Some(id) = crate::session_state::current_id()
        && let Ok(mut state) = crate::session_state::load(&id)
        && state.journal_active.is_some()
    {
        state.journal_active = None;
        state.inactive = None;
        let _ = crate::session_state::save(&id, &state);
    }
}

fn turn_on(api: &Api, tenant: &str, explicit: Option<&str>, json_mode: bool) -> Result<()> {
    if api.offline() {
        bail!("activating a project requires an online connection");
    }
    if let Some(slug) = explicit {
        return pause(api, tenant, slug, false, json_mode);
    }
    let Some(checkout) = checkout_identity::current() else {
        return crate::project_init::run(api, tenant, None, None, json_mode);
    };
    project_decline::clear(api.server(), tenant, &checkout)?;
    match known(api, tenant, &checkout)? {
        Some(slug) => pause(api, tenant, &slug, false, json_mode),
        None => crate::project_init::run(api, tenant, None, None, json_mode),
    }
}

fn turn_off(api: &Api, tenant: &str, explicit: Option<&str>, json_mode: bool) -> Result<()> {
    if let Some(slug) = explicit {
        return pause(api, tenant, slug, true, json_mode);
    }
    let Some(checkout) = checkout_identity::current() else {
        bail!("{}", crate::project::missing_here());
    };
    if let Some(slug) = known(api, tenant, &checkout)? {
        return pause(api, tenant, &slug, true, json_mode);
    }
    project_decline::decline(api.server(), tenant, &checkout)?;
    output::emit(
        &json!({"active": false, "declined": true}),
        "Code Journal stays off for this repository on this machine. Nothing was sent to the server; cj project activate turns it on.",
        json_mode,
    )
}

/// The checkout's project, if it has one; offline only a cached identity counts.
fn known(api: &Api, tenant: &str, checkout: &Checkout) -> Result<Option<String>> {
    if let Some(slug) = project_activation::cached(api, tenant, checkout) {
        return Ok(Some(slug));
    }
    if api.offline() {
        return Ok(None);
    }
    project_activation::lookup(api, tenant, checkout)
}

fn pause(api: &Api, tenant: &str, slug: &str, paused: bool, json_mode: bool) -> Result<()> {
    if api.offline() {
        bail!("pausing and activating a project require an online connection");
    }
    let base =
        project_bootstrap::read_path(api, &format!("/api/v1/tenants/{tenant}/projects/{slug}"))?;
    let result = api.post_noqueue(&format!("{base}/pause"), &json!({"paused": paused}))?;
    let project = &result["project"];
    super::archive::remember(
        api,
        &base,
        &json!({"archived": !project["archived_at"].is_null(), "paused": paused, "project": project}),
    )?;
    let name = project["slug"].as_str().unwrap_or(slug);
    let text = if paused {
        format!(
            "Paused Code Journal for project {name}. Its history stays available; cj project activate resumes recording."
        )
    } else {
        format!("Code Journal is active for project {name}.")
    };
    output::emit(&result, &text, json_mode)
}
