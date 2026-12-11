use crate::{api::Api, api_cache, output, project_bootstrap};
use anyhow::{Result, bail};
use serde_json::{Value, json};

pub fn run(api: &Api, tenant: &str, slug: &str, archived: bool, json_mode: bool) -> Result<()> {
    if api.offline() {
        bail!("archiving and restoring a project require an online connection");
    }
    let base =
        project_bootstrap::read_path(api, &format!("/api/v1/tenants/{tenant}/projects/{slug}"))?;
    let result = api.post_noqueue(&format!("{base}/archive"), &json!({"archived": archived}))?;
    remember(
        api,
        &base,
        &json!({"archived": archived, "project": result["project"]}),
    )?;
    output::emit(
        &result,
        &format!(
            "{} project {}.",
            if archived { "Archived" } else { "Restored" },
            result["project"]["slug"].as_str().unwrap_or(slug)
        ),
        json_mode,
    )
}

/// Records whether the project is archived or paused, so hooks and offline briefs stay quiet.
pub fn remember(api: &Api, base: &str, brief: &Value) -> Result<()> {
    let project = &brief["project"];
    api_cache::write(
        api.server(),
        &api.token,
        &format!("{base}/archive-state"),
        &json!({"archived": brief["archived"] == true, "paused": brief["paused"] == true,
            "project": {"id": project["id"], "slug": project["slug"], "name": project["name"],
            "archived_at": project["archived_at"], "paused_at": project["paused_at"]}}),
    )
}

pub fn cached(api: &Api, base: &str) -> Option<Value> {
    let known = api_cache::read(api.server(), &api.token, &format!("{base}/archive-state")).ok()?;
    if known["archived"] == true {
        return Some(json!({"archived": true, "project": known["project"],
            "message": "This project is archived and read-only. Restore it explicitly before writing."}));
    }
    (known["paused"] == true).then(|| {
        json!({"paused": true, "project": known["project"],
        "message": "Code Journal is paused for this project. Activate it explicitly before writing."})
    })
}

/// An archived or paused brief, which carries only its notice.
pub fn locked(brief: &Value) -> bool {
    brief["archived"] == true || brief["paused"] == true
}

pub fn message(brief: &Value) -> String {
    let slug = brief["project"]["slug"].as_str().unwrap_or("SLUG");
    if brief["archived"] != true {
        return format!(
            "Project: {slug}\nPaused: Code Journal records nothing for this project. History is available through explicit reads.\nActivate only when the user asks: cj project activate --project {slug}"
        );
    }
    format!(
        "Project: {slug}\nArchived: read-only. History is available through explicit reads.\nRestore only when the user asks: cj project restore --project {slug}"
    )
}

pub fn current() -> Option<Value> {
    let config = crate::config::Config::load().ok()?;
    let token = config.token().ok()?;
    let mut api = Api::new(&config.server, &token).ok()?;
    api.set_offline(true);
    let preferred = match crate::project_folder::scope(&api, &config.tenant) {
        crate::project_folder::Scope::Named(slug) => Some(slug),
        crate::project_folder::Scope::Checkout => std::env::var("CJ_PROJECT").ok(),
        _ => return None,
    };
    api.set_auto_project(preferred.is_none());
    let slug = crate::project::slug(preferred.as_deref()).ok()?;
    let path = format!("/api/v1/tenants/{}/projects/{slug}", config.tenant);
    let base = project_bootstrap::read_path(&api, &path).ok()?;
    cached(&api, &base)
}

pub fn validate_cached(api: &Api, base: &str, brief: Value) -> Result<Value> {
    let known = api_cache::read(api.server(), &api.token, &format!("{base}/archive-state"));
    let known = known.ok();
    if brief["archived"] == true
        && known
            .as_ref()
            .is_some_and(|state| state["archived"] == false)
    {
        bail!("This project was restored. Run cj brief online to refresh its context.");
    }
    if brief["paused"] == true && known.is_some_and(|state| state["paused"] == false) {
        bail!("This project was activated. Run cj brief online to refresh its context.");
    }
    Ok(brief)
}
