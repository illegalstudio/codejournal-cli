use crate::api::Api;
use crate::plan_show::{self, Selection};
use anyhow::Result;
use serde_json::Value;

/// Answers `cj show ID` for an ID that names no entry: shows the one log, task, plan, doc or
/// feedback report it names, since briefs print short IDs of every kind side by side.
pub fn other_record(
    api: &Api,
    tenant: &str,
    id: &str,
    json_mode: bool,
    error: anyhow::Error,
) -> Result<()> {
    let Some(record) = lookup(api, tenant, id) else {
        return Err(error.context("cj show reads knowledge entries; use cj log show ID for a work log, or cj task show ID, cj plan show ID, cj doc show ID or cj feedback show ID for other records"));
    };
    let (kind, full, command) = (
        text(&record["type"]),
        text(&record["id"]),
        text(&record["command"]),
    );
    if !matches!(kind, "log" | "task" | "plan" | "doc" | "feedback") {
        return Err(error.context(format!(
            "This ID identifies a {kind}; read it with {command}"
        )));
    }
    eprintln!("{id} identifies a {kind}, not a knowledge entry; showing it as `{command}` would.");
    match kind {
        "log" => crate::log_show::run(api, tenant, full, false, json_mode),
        "task" => crate::task_show::show(api, tenant, None, full, false, json_mode),
        "feedback" => crate::feedback_show::show(api, tenant, full, json_mode),
        _ => {
            let kind = if kind == "doc" { "docs" } else { "plans" };
            plan_show::show(api, tenant, kind, full, current(), json_mode)
        }
    }
}

/// The single record of any kind whose ID starts with `id`.
fn lookup(api: &Api, tenant: &str, id: &str) -> Option<Value> {
    if api.offline() {
        return None;
    }
    let mut found = api
        .get(&format!("/api/v1/tenants/{tenant}/records/{id}"))
        .ok()?;
    match found["matches"].as_array_mut() {
        Some(items) if items.len() == 1 && items[0]["command"].is_string() => items.pop(),
        _ => None,
    }
}

/// What `cj plan show ID` and `cj doc show ID` read without options.
fn current() -> Selection {
    Selection {
        revision: None,
        history: false,
        all_revisions: false,
        before_revision: None,
        body_only: false,
        section: None,
        max_lines: None,
        fresh: false,
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}
