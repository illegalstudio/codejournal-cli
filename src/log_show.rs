use crate::{api::Api, output};
use anyhow::Result;
use serde_json::Value;

pub fn run(api: &Api, tenant: &str, id: &str, body_only: bool, json_mode: bool) -> Result<()> {
    let result = match api.get(&format!("/api/v1/tenants/{tenant}/logs/{id}")) {
        Ok(result) => {
            if result["cached"] != true {
                crate::log_cache::remember(api, tenant, std::slice::from_ref(&result["log"]));
            }
            result
        }
        Err(error)
            if error
                .downcast_ref::<crate::api_read::NoCachedResponse>()
                .is_some() =>
        {
            let log = crate::log_cache::find(api, tenant, id).ok_or(error)?;
            eprintln!(
                "The server could not be reached; showing the copy of this log kept from a recent brief or log read, which may be outdated."
            );
            serde_json::json!({"log": log, "cached": true})
        }
        Err(error) => return Err(error),
    };
    let log = &result["log"];
    if body_only && !json_mode {
        crate::stdout::println!("{}", text(&log["body"]));
        return Ok(());
    }
    let mut lines = vec![
        format!("id:        {}", text(&log["id"]).replace('-', "")),
        format!("project:   {}", text(&log["project_slug"])),
        format!("status:    {}", text(&log["status"])),
        format!("created:   {}", text(&log["created_at"])),
        format!("agent:     {}", text(&log["agent"])),
    ];
    if let Some(revision) = log["revision"].as_u64() {
        lines.push(format!(
            "revision:  {revision} (use --base {revision} for amendments)"
        ));
    }
    if let Some(plan) = log["plan_id"].as_str() {
        lines.push(format!("plan:      {}", plan.replace('-', "")));
    }
    for reference in log["refs"].as_array().into_iter().flatten() {
        lines.push(format!(
            "ref:       {}:{}",
            text(&reference["kind"]),
            text(&reference["value"])
        ));
    }
    lines.extend([
        String::new(),
        text(&log["title"]).to_owned(),
        String::new(),
        text(&log["body"]).to_owned(),
    ]);
    output::emit(&result, &lines.join("\n"), json_mode)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}
