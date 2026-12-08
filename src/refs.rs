use crate::{path_ref, shorthand};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// Help text shared by every `--ref` flag.
pub const HELP: &str = "Reference, repeatable (maximum 30 unique references): path:FILE, file:/absolute/path (this host), host:HOST:/path, commit:SHA, branch:NAME, issue:#N, a URL, or GitHub shorthand such as owner/repo#12";

pub const UPDATE_HELP: &str = "Replace the entire ref list (maximum 30 unique references); omit --ref to keep existing refs. Use path:FILE, file:/absolute/path (this host), host:HOST:/path, commit:SHA, branch:NAME, issue:#N, URLs, or GitHub shorthand.";

pub const ADD_HELP: &str = "Add a reference and keep the existing ones, repeatable; same forms as --ref. The list still holds at most 30 unique references.";

pub const REMOVE_HELP: &str = "Remove a stored reference and keep the others, repeatable; same forms as --ref, and it must name a stored reference. Combine it with --add-ref to make room in a full list.";

pub const TOPICS_HELP: &str = "Docs only: the existing topics this doc covers, comma-separated, replacing the declared list. The brief stops proposing a new doc for a covered topic.";

/// The most unique references the server keeps on one record.
pub const LIMIT: usize = 30;

/// The reference flags of a plan or doc update: replace the list, or edit it in place.
#[derive(clap::Args)]
pub struct Edits {
    #[arg(long = "ref", help = UPDATE_HELP)]
    pub refs: Vec<String>,
    #[arg(long = "add-ref", conflicts_with = "refs", help = ADD_HELP)]
    pub add_refs: Vec<String>,
    #[arg(long = "remove-ref", conflicts_with = "refs", help = REMOVE_HELP)]
    pub remove_refs: Vec<String>,
}

impl Edits {
    pub fn is_empty(&self) -> bool {
        self.refs.is_empty() && !self.in_place()
    }

    /// Whether the edit keeps the stored list and adds to or removes from it.
    pub fn in_place(&self) -> bool {
        !self.add_refs.is_empty() || !self.remove_refs.is_empty()
    }

    /// Adds the non-empty reference fields to a request body.
    pub fn apply(&self, payload: &mut Value) -> Result<()> {
        for (key, values) in [
            ("refs", &self.refs),
            ("add_refs", &self.add_refs),
            ("remove_refs", &self.remove_refs),
        ] {
            if !values.is_empty() {
                payload[key] = json!(parse_all(values)?);
            }
        }
        Ok(())
    }
}

/// The error for a server that answered without reference counts, so it ignored an in-place edit.
pub fn unsupported_edit() -> anyhow::Error {
    anyhow::anyhow!(
        "this server does not support --add-ref or --remove-ref and left the references unchanged; update the server, or resend the complete list with --ref"
    )
}

pub fn parse_all(values: &[String]) -> Result<Vec<Value>> {
    let mut parsed = Vec::new();
    for value in values {
        let item = parse(value)?;
        if !parsed.contains(&item) {
            parsed.push(item);
        }
    }
    if parsed.len() > LIMIT {
        bail!(
            "at most 30 references are allowed; group related paths under a subsystem or split the document, without dropping sources silently"
        );
    }
    Ok(parsed)
}

fn parse(raw: &str) -> Result<Value> {
    let raw = raw.trim();
    let expanded = if let Some(url) = crate::host_ref::parse(raw)? {
        format!("url:{url}")
    } else if raw.starts_with("file://") {
        format!("url:{raw}")
    } else if raw.starts_with("https://") || raw.starts_with("http://") {
        format!("url:{raw}")
    } else if let Some(value) = shorthand::expand(raw) {
        value?
    } else {
        raw.to_owned()
    };
    let (kind, value) = expanded.split_once(':').with_context(|| invalid_ref(raw))?;
    let kind = kind.trim().to_ascii_lowercase();
    let value = value.trim();
    if !["path", "commit", "branch", "url", "issue"].contains(&kind.as_str()) || value.is_empty() {
        bail!("{}", invalid_ref(raw));
    }
    let value = if kind == "path" {
        path_ref::normalize(value)?
    } else if kind == "commit" && value == "HEAD" {
        crate::session_git::head(&std::env::current_dir()?)
            .context("cannot resolve commit:HEAD outside a Git checkout")?
    } else {
        value.to_owned()
    };
    Ok(json!({"kind": kind, "value": value}))
}

fn invalid_ref(raw: &str) -> String {
    format!("invalid ref: {raw}. {HELP}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_and_urls_are_normalized_without_a_remote() {
        assert_eq!(
            parse("#42").unwrap(),
            json!({"kind": "issue", "value": "#42"})
        );
        assert_eq!(
            parse("issue#5").unwrap(),
            json!({"kind": "issue", "value": "#5"})
        );
        assert_eq!(
            parse("path:/docs/").unwrap(),
            json!({"kind": "path", "value": "docs"})
        );
        assert!(parse("path:../secret").is_err());
    }

    #[test]
    fn invalid_ref_errors_show_supported_forms() {
        let message = parse("src/example.rs:55").unwrap_err().to_string();
        assert!(message.contains("path:FILE"));
        assert!(message.contains("commit:SHA"));
    }
}
