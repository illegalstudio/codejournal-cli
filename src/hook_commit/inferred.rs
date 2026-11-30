//! The commits a `git commit` command made when its output does not name them. Codex runs the
//! PostToolUse hook of a command that outlived its first wait only when a later poll collects the
//! rest of its output, so the "[branch sha] subject" line never reaches the hook.
use crate::session_git;
use crate::session_state::{self, SessionState};
use std::path::Path;

/// What the `git commit` invocations of one command say about their messages.
#[derive(Debug, Default, PartialEq)]
struct Messages {
    subjects: Vec<String>,
    /// Some invocation passed no literal message (an editor, a file or a substitution).
    unknown: bool,
}

/// Commits recorded in `target`'s HEAD reflog after the turn started and not reachable from the
/// HEAD it started at, whose subject is a message the command passed, plus the newest one when a
/// message cannot be read from the command. Commits a session already captured are skipped.
pub fn commits(command: &str, target: &Path, state: &SessionState) -> Vec<String> {
    let (Some(messages), Some(since)) = (messages(command), turn_start(state)) else {
        return Vec::new();
    };
    let others = session_state::others().unwrap_or_default();
    let captured = |sha: &str| {
        state.commits.iter().any(|known| known == sha)
            || others.iter().any(|other| {
                other.session_id != state.session_id
                    && other.commits.iter().any(|known| known == sha)
            })
    };
    let earlier = |sha: &str| {
        state.turn_head.as_deref().is_some_and(|head| {
            session_git::command(target, &["merge-base", "--is-ancestor", sha, head]).is_some()
        })
    };
    let candidates: Vec<(String, String)> = reflog(target, since)
        .into_iter()
        .filter(|(sha, _)| !captured(sha) && !earlier(sha))
        .collect();
    let mut found: Vec<String> = Vec::new();
    let newest = candidates.first().filter(|_| messages.unknown);
    for (sha, _) in newest.into_iter().chain(
        candidates
            .iter()
            .filter(|(_, subject)| messages.subjects.contains(subject)),
    ) {
        if !found.contains(sha) {
            found.push(sha.clone());
        }
    }
    // The reflog lists the newest first; captured commits are kept oldest first.
    found.reverse();
    found
}

fn turn_start(state: &SessionState) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(&state.turn_started_at)
        .ok()
        .map(|time| time.timestamp())
}

/// HEAD reflog entries of `target` that record a commit after `since` (Unix seconds), newest
/// first, as (sha, subject). Reflog times have whole seconds, so a commit in the very second
/// the turn started is left out rather than risking one made just before it.
fn reflog(target: &Path, since: i64) -> Vec<(String, String)> {
    let format = "--format=%H%x1f%gd%x1f%gs";
    let args = ["reflog", "show", "--date=unix", format, "-n", "200", "HEAD"];
    let Some(text) = session_git::command(target, &args) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\u{1f}');
            let sha = parts.next()?;
            let time = parts.next()?.rsplit_once("@{")?.1.strip_suffix('}')?;
            let subject = parts.next()?.strip_prefix("commit")?.split_once(": ")?.1;
            (time.parse::<i64>().ok()? > since).then(|| (sha.to_owned(), subject.to_owned()))
        })
        .collect()
}

/// The messages of the `git commit` invocations in `command`, or None when it makes no commit.
fn messages(command: &str) -> Option<Messages> {
    let tokens = shell_words::split(command).ok()?;
    let mut result = Messages::default();
    let mut found = false;
    let mut index = 0;
    while index < tokens.len() {
        let mut at = index + 1;
        if tokens.get(at).is_some_and(|token| token == "-C") {
            at += 2;
        }
        if tokens[index] != "git" || tokens.get(at).is_none_or(|token| token != "commit") {
            index += 1;
            continue;
        }
        let end = tokens[at..]
            .iter()
            .position(|token| matches!(token.as_str(), "&&" | "||" | ";" | "|" | "&"))
            .map_or(tokens.len(), |offset| at + offset);
        let args = &tokens[at + 1..end];
        index = end;
        if args.iter().any(|arg| arg == "--dry-run") {
            continue;
        }
        found = true;
        match subject(args) {
            Some(subject) => result.subjects.push(subject),
            None => result.unknown = true,
        }
    }
    found.then_some(result)
}

/// The subject of the first message an invocation passes with -m or --message, when it is
/// literal text rather than a command substitution.
fn subject(args: &[String]) -> Option<String> {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let value = if arg == "-m" || arg == "--message" {
            args.next()?.clone()
        } else if let Some(rest) = arg.strip_prefix("--message=") {
            rest.to_owned()
        } else if let Some(flags) = arg
            .strip_prefix('-')
            .filter(|flags| !flags.starts_with('-'))
        {
            match flags.find('m') {
                Some(at) if at + 1 == flags.len() => args.next()?.clone(),
                Some(at) => flags[at + 1..].to_owned(),
                None => continue,
            }
        } else {
            continue;
        };
        let line = value.lines().map(str::trim).find(|line| !line.is_empty())?;
        let line = line.trim_end_matches(';').trim_end();
        return (!line.contains("$(") && !line.contains('`')).then(|| line.to_owned());
    }
    None
}

#[cfg(test)]
mod tests;
