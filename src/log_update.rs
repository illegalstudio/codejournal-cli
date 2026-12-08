use crate::{api::Api, input, log_args::LogUpdateArgs, output, refs};
use anyhow::Result;
use serde_json::json;

pub fn run(api: &Api, tenant: &str, args: LogUpdateArgs, json_mode: bool) -> Result<()> {
    let references = refs::parse_all(&args.refs)?;
    let has_body = args.body.is_some() || args.body_file.is_some();
    let content_change = has_body || args.status.is_some();
    let mut payload = json!({});
    if args.clear_refs || !args.refs.is_empty() {
        payload["refs"] = json!(references);
    }
    for (key, values) in [
        ("add_refs", &args.add_refs),
        ("remove_refs", &args.remove_refs),
    ] {
        if !values.is_empty() {
            payload[key] = json!(refs::parse_all(values)?);
        }
    }
    let in_place = !args.add_refs.is_empty() || !args.remove_refs.is_empty();
    if has_body {
        let body = input::optional_body(args.body, args.body_file)?;
        anyhow::ensure!(
            body.chars().count() <= 100_000,
            "work log body exceeds 100000 characters; nothing was sent or queued"
        );
        payload["body"] = json!(body);
    }
    if let Some(status) = args.status {
        payload["status"] = json!(status);
    }
    let id = &args.id;
    let path = format!("/api/v1/tenants/{tenant}/logs/{id}");
    let endpoint = if let Some(base) = args.base {
        payload["based_on"] = json!(base);
        format!("{path}/amend")
    } else {
        path
    };
    let mut result = api.patch(&endpoint, &payload)?;
    if let Some(base) = args.base {
        anyhow::ensure!(
            result["log"]["revision"].as_u64() == Some(u64::from(base) + 1),
            "the server did not confirm the protected log amendment; inspect the current log before retrying"
        );
        if content_change {
            crate::log_commits::amendment(id)?;
        }
    }
    let mut text = if args.base.is_some() {
        format!(
            "Updated work log {id} to revision {}.",
            result["log"]["revision"]
        )
    } else {
        format!("Updated refs of work log {id}.")
    };
    match (
        result["log"]["refs_before"].as_u64(),
        result["log"]["refs_after"].as_u64(),
    ) {
        (Some(before), Some(after)) if !in_place => {
            text.push_str(&format!(" Refs: replaced {before} with {after}."));
        }
        (Some(before), Some(after)) => {
            text.push_str(&format!(" Refs: {before} before, {after} now."));
        }
        _ if in_place => return Err(refs::unsupported_edit()),
        _ => {}
    }
    result["body_omitted"] = json!(result["log"].get("body").is_none());
    if result["body_omitted"] == true {
        result["readback_command"] = json!(format!("cj log show {id} --json"));
    }
    output::emit(&result, &text, json_mode)
}
