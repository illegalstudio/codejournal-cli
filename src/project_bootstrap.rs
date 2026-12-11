use crate::api_cache;
use crate::request_outbox;
use crate::{api::Api, attribution, checkout_identity, project};
use anyhow::{Result, bail};
use serde_json::json;

mod resolve;

pub fn tenant_for_path(api: &Api, path: &str) -> Option<String> {
    let parts = matching_parts(api, path)?;
    (parts.len() >= 7 && parts[6] != "paths").then(|| parts[3].to_owned())
}

fn matching_parts<'a>(api: &Api, path: &'a str) -> Option<Vec<&'a str>> {
    if !api.auto_project {
        return None;
    }
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() < 6 || parts[0..3] != ["api", "v1", "tenants"] || parts[4] != "projects" {
        return None;
    }
    (project::slug(None).ok()?.as_str() == parts[5]).then_some(parts)
}

pub fn read_path(api: &Api, path: &str) -> Result<String> {
    let Some(parts) = matching_parts(api, path) else {
        return Ok(path.to_owned());
    };
    let tenant = parts[3];
    let checkout =
        checkout_identity::current().ok_or_else(|| anyhow::anyhow!("Git checkout missing"))?;
    let key = cache_key(
        tenant,
        &checkout.root.to_string_lossy(),
        checkout.origin.as_deref(),
    );
    if let Ok(cached) = api_cache::read(api.server(), &api.token, &key)
        && let Some(slug) = cached["slug"].as_str()
    {
        return Ok(replace_slug(
            path,
            &crate::project_cache::canonical(api, tenant, slug)?,
        ));
    }
    if api.offline() {
        bail!("no cached project identity for this checkout");
    }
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
    let found = resolve::checkout(api, &endpoint, tenant, parts[5])?;
    let canonical = found["project"]["slug"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("project resolver returned no slug"))?;
    api_cache::write(api.server(), &api.token, &key, &json!({"slug": canonical}))?;
    Ok(replace_slug(path, canonical))
}

pub fn resolved_slug(api: &Api, tenant: &str, explicit: Option<&str>) -> Result<String> {
    if explicit.is_some() || !api.auto_project {
        return project::slug(explicit);
    }
    let current = project::slug(None)?;
    let path = read_path(api, &format!("/api/v1/tenants/{tenant}/projects/{current}"))?;
    Ok(path.rsplit('/').next().unwrap_or(&current).to_owned())
}

/// The project slug for a write from the current checkout. Writes never create a project: a
/// checkout whose project the user has not activated is refused with what to ask the user.
pub fn ensure(api: &Api, tenant: &str, force: bool) -> Result<String> {
    let slug = project::slug(None)?;
    let base = format!("/api/v1/tenants/{tenant}/projects");
    let Some(checkout) = checkout_identity::current() else {
        bail!("{}", project::missing_here());
    };
    if !force && let Some(known) = crate::project_activation::cached(api, tenant, &checkout) {
        return Ok(known);
    }
    if api.offline() {
        if request_outbox::has_project_init(api.server(), &base, &slug)? {
            return Ok(slug);
        }
        bail!("no cached project identity for this checkout; reconnect and retry");
    }
    match crate::project_activation::lookup(api, tenant, &checkout)? {
        Some(known) => Ok(known),
        None => bail!(
            "{}",
            crate::project_activation::refusal(api, tenant, &checkout)
        ),
    }
}

pub(crate) fn cache_key(tenant: &str, path: &str, remote: Option<&str>) -> String {
    format!("/local-project/{tenant}/{path}/{}", remote.unwrap_or(""))
}

pub fn replace_slug(path: &str, slug: &str) -> String {
    let mut parts = path.split('/').collect::<Vec<_>>();
    if parts.len() > 6 {
        parts[6] = slug;
    }
    parts.join("/")
}
