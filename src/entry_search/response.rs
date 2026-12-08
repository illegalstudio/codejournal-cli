use super::format;
use crate::output;
use anyhow::Result;
use serde_json::{Value, json};

pub fn emit(
    response: Value,
    params: &[(&str, String)],
    all_projects: bool,
    json_mode: bool,
) -> Result<()> {
    let entries = response["entries"].as_array().cloned().unwrap_or_default();
    let verbose = params
        .iter()
        .any(|(key, value)| *key == "summary" && value == "0");
    let mut lines: Vec<_> = entries
        .iter()
        .map(|entry| {
            let mut line = format::line(entry, all_projects);
            if verbose {
                for detail in entry["body"].as_str().unwrap_or("").lines() {
                    line.push_str(&format!("\n      {detail}"));
                }
            }
            line
        })
        .collect();
    let mut notices = super::empty::notices(params, entries.is_empty());
    if entries.is_empty() {
        lines.push("No matching entries.".to_owned());
    }
    if let Some(index) = response["local_index"].as_object() {
        notices.push(format!(
            "Not a live search: these results come from the {} entries that searches on this machine saw between {} and {}. Entries never seen here are missing and statuses may have changed; retry online for a complete search.",
            index["indexed"],
            index["oldest_seen_at"].as_str().unwrap_or("an unknown time"),
            index["newest_seen_at"].as_str().unwrap_or("an unknown time")
        ));
    } else if response["cached"] == true {
        notices.push(format!(
            "Not a live search: these are the results the same search returned {}; they may be outdated.",
            response["cached_at"].as_str().map_or("earlier".to_owned(), |at| format!("at {at}"))
        ));
    }
    if response["relaxed"] == true {
        notices.push("No entries matched all terms; this explicit relaxed search retried with ranked any-term matching.".to_owned());
    }
    if let Some(documents) = response["documents"]
        .as_array()
        .filter(|items| !items.is_empty())
    {
        let exact = response["reference_filter"].is_object()
            || params
                .iter()
                .any(|(key, value)| matches!(*key, "literal" | "whole_word") && value == "1");
        lines.push(
            if response["reference_filter"].is_object() {
                "Documents with this exact reference:"
            } else if exact {
                "Current documents matching this phrase:"
            } else {
                "Related current documents (each holds some of your terms, possibly far apart):"
            }
            .to_owned(),
        );
        // A long document holds common words by chance: list titles, and excerpts on request.
        let excerpts = exact || verbose;
        for doc in documents {
            let id: String = doc["id"]
                .as_str()
                .unwrap_or("")
                .replace('-', "")
                .chars()
                .take(8)
                .collect();
            let mut line = format!("  {id}  {}", doc["title"].as_str().unwrap_or(""));
            if excerpts {
                line.push_str(&format!(
                    "\n      match: {}",
                    doc["match_excerpt"].as_str().unwrap_or("")
                ));
            }
            lines.push(line);
        }
        if !excerpts {
            lines.push(
                "  Read one with cj doc show ID, or add --verbose for matching excerpts."
                    .to_owned(),
            );
        }
    }
    let stems = entries
        .iter()
        .filter(|entry| entry["match_quality"] == "stems")
        .count();
    let labelled = entries
        .iter()
        .any(|entry| entry["match_quality"].is_string());
    if stems > 0 && stems * 2 >= entries.len() {
        notices.push(format!(
            "{stems} of {} results match only stemmed forms of your words; retry with --literal or --whole-word for the exact wording, or --topic to narrow the subsystem.",
            entries.len()
        ));
    }
    if let Some((_, query)) = params.iter().find(|(key, _)| *key == "q")
        && !labelled
        && !query.contains(char::is_whitespace)
        && !params
            .iter()
            .any(|(key, value)| *key == "whole_word" && value == "1")
        && !entries.is_empty()
    {
        let pattern = regex::Regex::new(&format!(
            r"(?i)(?:^|[^\pL\pN_]){}(?:$|[^\pL\pN_])",
            regex::escape(query)
        ))?;
        if entries.iter().all(|entry| {
            entry["match_excerpt"].is_string()
                && !pattern.is_match(&format!(
                    "{} {}",
                    entry["title"].as_str().unwrap_or(""),
                    entry["match_excerpt"].as_str().unwrap_or("")
                ))
        }) {
            notices.push("Results may include stem or substring matches. Retry with --whole-word for exact word boundaries, or --topic to narrow the subsystem.".to_owned());
        }
    }
    let payload = json!({
        "project": response["project"], "entries": entries, "documents": response["documents"],
        "relaxed":response["relaxed"] == true,"reference_filter":response["reference_filter"],
        "cached": response["cached"] == true, "cached_at": response["cached_at"],
        "local_index": response["local_index"], "notices": notices,
    });
    output::emit(
        &payload,
        &lines
            .into_iter()
            .chain(notices)
            .collect::<Vec<_>>()
            .join("\n"),
        json_mode,
    )
}
