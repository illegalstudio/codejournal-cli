//! The files a checkout changed, which the brief uses to rank related knowledge.
use crate::git;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub fn changed_files() -> Option<Value> {
    git::root()?;
    let branch = git::output(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let base = ["origin/main", "origin/master", "main", "master"]
        .into_iter()
        .find(|candidate| git::output(&["rev-parse", "--verify", candidate]).is_some())
        .map(str::to_owned);
    let mut files = BTreeSet::new();
    let mut compared = None;
    if let (Some(branch), Some(base)) = (&branch, &base) {
        if branch != base.trim_start_matches("origin/") {
            if let Some(merge_base) = git::output(&["merge-base", "HEAD", base]) {
                compared = Some(base.clone());
                add_lines(
                    &mut files,
                    git::output(&["diff", "--name-only", &merge_base, "HEAD"]),
                );
            }
        }
    }
    add_lines(&mut files, git::output(&["diff", "--name-only", "HEAD"]));
    add_lines(
        &mut files,
        git::output(&["ls-files", "--others", "--exclude-standard"]),
    );
    Some(json!({"branch": branch, "compared_to": compared,
        "files": files.into_iter().take(1000).collect::<Vec<_>>()}))
}

fn add_lines(files: &mut BTreeSet<String>, text: Option<String>) {
    for line in text.unwrap_or_default().lines() {
        if !line.is_empty() {
            files.insert(line.to_owned());
        }
    }
}
