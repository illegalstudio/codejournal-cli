use crate::{session_git, session_state};
use anyhow::Result;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

pub fn brief(cwd: &Path, source: &str, agent: &str, session: &str) -> Result<()> {
    let notice = crate::hook_auth::notice();
    let Some(cache) = crate::hook_brief::cache_path(cwd) else {
        if let Some(notice) = notice {
            context("SessionStart", &notice);
        }
        return Ok(());
    };
    let text = notice
        .is_none()
        .then(|| crate::hook_brief::online(source, agent, session))
        .flatten()
        .or_else(|| fs::read_to_string(&cache).ok());
    let notice = notice.or_else(crate::api_upgrade::notice);
    if let Some(text) = text {
        let message = notice
            .as_ref()
            .map_or_else(|| text.clone(), |notice| format!("{notice}\n\n{text}"));
        if crate::project_commands::archive::current().is_some() {
            crate::stdout::println!(
                "{}",
                json!({"journal_active": false, "hookSpecificOutput": {
                    "hookEventName": "SessionStart", "additionalContext": message
                }})
            );
        } else if source == "compact" {
            context(
                "SessionStart",
                &format!(
                    "The conversation was just compacted: before continuing, record with `cj add` any non-obvious fact you learned that the summary may have lost.\n\n{}",
                    message
                ),
            );
        } else {
            context("SessionStart", &message);
        }
        if let Some(parent) = cache.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(cache, text)?;
    } else if let Some(notice) = notice {
        context("SessionStart", &notice);
    }
    Ok(())
}

pub fn conflicts(warnings: &[String]) {
    if warnings.is_empty() {
        return;
    }
    context(
        "PreToolUse",
        &format!(
            "Code Journal: {}. Check the current content before editing and coordinate with the other session.",
            warnings.join("; ")
        ),
    );
}

pub fn stop(payload: &Value, cwd: &Path, state: &mut session_state::SessionState) {
    if state.journal_active != Some(true)
        || payload["stop_hook_active"].as_bool() == Some(true)
        || crate::project_commands::archive::current().is_some()
    {
        return;
    }
    let turn = if state.turn_started_at.is_empty() {
        &state.started_at
    } else {
        &state.turn_started_at
    };
    let checkout = session_git::checkout(cwd);
    let moved = state.turn_commits.iter().any(|sha| {
        !state.logged.contains(sha)
            && state.commit_checkouts.get(sha) == checkout.as_ref()
            && session_git::reachable(cwd, sha)
    });
    let logged = state.last_log_at.as_ref().is_some_and(|at| at >= turn);
    if (state.turn_files.is_empty() && !moved)
        || logged
        || state.reminded_turn.as_ref() == Some(turn)
    {
        return;
    }
    state.reminded_turn = Some(turn.to_owned());
    let what = if moved && !state.turn_files.is_empty() {
        format!(
            "changed {} file(s) and made commits",
            state.turn_files.len()
        )
    } else if moved {
        "made commits".to_owned()
    } else {
        format!("changed {} file(s)", state.turn_files.len())
    };
    crate::stdout::println!(
        "{}",
        json!({"decision": "block", "reason": format!("Code Journal: this turn {what} but no `cj log add` was recorded. Log it once now with `cj log add --title \"...\" --agent {}` and record any non-obvious fact with `cj add`. This reminder appears once per turn.", state.agent)})
    );
}

/// Why this session records nothing: a repository the user never activated, one they turned
/// off on this machine, or a folder outside any project.
pub fn inactive(reason: Option<&str>) {
    let notice = match reason {
        Some("new") => NEW_REPOSITORY.to_owned(),
        Some("declined") => DECLINED_REPOSITORY.to_owned(),
        _ => crate::project_folder::notice(),
    };
    crate::stdout::println!(
        "{}",
        json!({"journal_active": false, "hookSpecificOutput": {
            "hookEventName": "SessionStart", "additionalContext": notice
        }})
    );
}

const NEW_REPOSITORY: &str = "Code Journal is not active in this repository yet, so nothing is being recorded. Ask the user once, early in this session, whether to turn it on here. If they agree, run `cj project activate`; if they decline, run `cj project deactivate` so agents stop asking on this machine. Until they decide, do not run cj commands that write here.";
const DECLINED_REPOSITORY: &str = "Code Journal is turned off for this repository on this machine, so nothing is being recorded. Do not record anything with cj here; run `cj project activate` only if the user asks to turn it on.";

fn context(event: &str, text: &str) {
    crate::stdout::println!(
        "{}",
        json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}})
    );
}
