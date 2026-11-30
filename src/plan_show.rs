use crate::api::Api;
use crate::plan_history;
use anyhow::{Context, Result, bail};
use lines::text;

mod lines;
pub(crate) mod size;

fn noun(kind: &str) -> &str {
    if kind == "docs" { "doc" } else { "plan" }
}

/// Which part of a plan or doc to show.
pub struct Selection {
    pub revision: Option<u32>,
    pub history: bool,
    pub all_revisions: bool,
    pub before_revision: Option<u32>,
    pub body_only: bool,
    pub section: Option<String>,
    pub max_lines: Option<u32>,
    /// Refuse a cached copy when the server cannot be reached.
    pub fresh: bool,
}

pub fn show(
    api: &Api,
    tenant: &str,
    kind: &str,
    id: &str,
    selection: Selection,
    json_mode: bool,
) -> Result<()> {
    let Selection {
        revision,
        history,
        all_revisions,
        before_revision,
        body_only,
        section,
        max_lines,
        fresh,
    } = selection;
    let mut params = Vec::new();
    if let Some(number) = revision {
        params.push(("revision", number.to_string()));
    }
    if history {
        params.push(("history_content", "0".to_owned()));
    } else {
        params.push(("history", if all_revisions { "1" } else { "0" }.to_owned()));
    }
    if let Some(before) = before_revision {
        params.push(("history_before", before.to_string()));
    }
    let selected = section.is_some() || max_lines.is_some();
    if let Some(section) = section {
        params.push(("section", section));
    }
    if let Some(lines) = max_lines {
        params.push(("max_lines", lines.to_string()));
    }
    let url = reqwest::Url::parse_with_params("http://local/", &params)?;
    let query = url
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    let result = api.get(&format!("/api/v1/tenants/{tenant}/{kind}/{id}{query}"))?;
    let cached = result["cached"] == true;
    if fresh && cached {
        bail!(
            "the server could not be reached, and --fresh refuses the cached copy; retry when it answers"
        );
    }
    anyhow::ensure!(
        !selected || result["body_selection"].is_object(),
        "this server does not support bounded section reads; update the server"
    );
    let item = &result[noun(kind)];
    if revision.is_none() && !history && !all_revisions {
        crate::plan_write::shown::remember(api, tenant, item, cached);
    }
    if body_only && !json_mode {
        crate::stdout::println!("{}", item["body"].as_str().context("missing body")?);
        return Ok(());
    }
    let mut lines = vec![
        format!("id:        {}", text(&item["id"]).replace('-', "")),
        format!(
            "project:   {}",
            if item["scope"] == "global" {
                "GLOBAL"
            } else {
                text(&item["project_slug"])
            }
        ),
        format!("status:    {}", text(&item["status"])),
        format!("revision:  {}", item["revision"]),
        format!("updated:   {}", text(&item["updated_at"])),
        format!("refs:      {}", lines::refs(&item["refs"])),
    ];
    lines.extend(lines::cache(&result));
    if kind == "docs" {
        lines.push(format!(
            "topics:    {}",
            lines::labels(&item["topics"], |topic| text(topic).to_owned())
        ));
    }
    if selected {
        lines.push(format!(
            "Selection: lines {}-{}, truncated={}",
            result["body_selection"]["start_line"],
            result["body_selection"]["end_line"],
            result["body_selection"]["truncated"]
        ));
    }
    if let Some(count) = result["revision_count"].as_u64() {
        lines.push(format!(
            "revisions: {count} (current {})",
            result["current_revision"]
        ));
    }
    lines.extend([
        "".to_owned(),
        text(&item["title"]).to_owned(),
        "".to_owned(),
        text(&item["body"]).to_owned(),
    ]);
    if history || all_revisions {
        plan_history::append(&mut lines, &result, noun(kind), id, all_revisions);
    }
    size::emit(&result, &lines.join("\n"), json_mode)
}
