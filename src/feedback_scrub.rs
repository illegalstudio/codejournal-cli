//! Feedback goes to one inbox that platform administrators read across every workspace, so a
//! report must not say whose machine, account or repository it came from. This removes the
//! identifiers the CLI can see locally; the server still masks recognizable secrets.

use regex::{NoExpand, Regex};

/// Account names too common to replace without mangling ordinary words.
const GENERIC: [&str; 9] = [
    "root",
    "user",
    "admin",
    "ubuntu",
    "runner",
    "unknown",
    "localhost",
    "local",
    "main",
];

pub struct Identifiers {
    /// Exact text and its replacement, longest first so a checkout path wins over the home path.
    literals: Vec<(String, &'static str)>,
    /// Whole words matched without case: account, machine and project names.
    words: Vec<(String, &'static str)>,
    workspace: Option<String>,
}

impl Identifiers {
    pub fn local(workspace: &str) -> Self {
        let checkout = crate::checkout_identity::current();
        let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().display().to_string());
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .ok();
        let mut roots = Vec::new();
        let (mut origin, mut slug) = (None, None);
        if let Some(checkout) = &checkout {
            roots.push(checkout.root.display().to_string());
            roots.extend(checkout.main_path().map(|path| path.display().to_string()));
            origin.clone_from(&checkout.origin);
            slug = Some(crate::project::slug_for(checkout));
        }
        Self::new(
            roots,
            home,
            origin,
            slug,
            Some(crate::attribution::host()),
            user,
        )
        .with_workspace(workspace)
    }

    pub fn new(
        roots: Vec<String>,
        home: Option<String>,
        origin: Option<String>,
        project: Option<String>,
        host: Option<String>,
        user: Option<String>,
    ) -> Self {
        let mut literals: Vec<(String, &'static str)> =
            roots.into_iter().map(|root| (root, "<repo>")).collect();
        literals.extend(home.map(|home| (home, "~")));
        if let Some(origin) = origin {
            // A normalized origin is host/owner/name; the owner/name part also appears in raw URLs.
            if let Some((_, path)) = origin.split_once('/') {
                literals.push((path.to_owned(), "<repository>"));
            }
            literals.push((origin, "<repository>"));
        }
        literals.retain(|(text, _)| text.len() > 1);
        literals.sort_by_key(|(text, _)| std::cmp::Reverse(text.len()));
        let words = [(project, "<project>"), (host, "<host>"), (user, "<user>")]
            .into_iter()
            .filter_map(|(value, label)| value.map(|value| (value, label)))
            .filter(|(value, _)| {
                value.len() >= 3 && !GENERIC.contains(&value.to_lowercase().as_str())
            })
            .collect();
        Self {
            literals,
            words,
            workspace: None,
        }
    }

    fn with_workspace(mut self, workspace: &str) -> Self {
        self.workspace = Some(workspace.to_owned()).filter(|slug| !slug.is_empty());
        self
    }

    /// The text without local identifiers, and how many were replaced.
    pub fn scrub(&self, text: &str) -> (String, usize) {
        let mut text = Scrubbed {
            text: text.to_owned(),
            count: 0,
        };
        for (literal, label) in &self.literals {
            text.replace(&regex::escape(literal), label);
        }
        if let Some(slug) = &self.workspace {
            let slug = regex::escape(slug);
            text.replace(&format!(r"/t/{slug}\b"), "/t/<workspace>");
            text.replace(&format!(r"tenants/{slug}\b"), "tenants/<workspace>");
        }
        text.emails();
        for (word, label) in &self.words {
            text.replace(&format!(r"(?i)\b{}\b", regex::escape(word)), label);
        }
        (text.text, text.count)
    }
}

struct Scrubbed {
    text: String,
    count: usize,
}

impl Scrubbed {
    fn replace(&mut self, pattern: &str, label: &str) {
        if let Ok(regex) = Regex::new(pattern) {
            self.count += regex.find_iter(&self.text).count();
            self.text = regex.replace_all(&self.text, NoExpand(label)).into_owned();
        }
    }

    fn emails(&mut self) {
        let Ok(emails) = Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}") else {
            return;
        };
        let mut count = 0;
        self.text = emails
            .replace_all(&self.text, |found: &regex::Captures| {
                // SSH remotes such as git@host:owner/name look like addresses but name no person.
                if found[0].to_lowercase().starts_with("git@") {
                    found[0].to_owned()
                } else {
                    count += 1;
                    "<email>".to_owned()
                }
            })
            .into_owned();
        self.count += count;
    }
}

#[cfg(test)]
#[path = "feedback_scrub_tests.rs"]
mod tests;
