use crate::api::Api;
use crate::hook_project;
use crate::request_outbox::pass::rejected_for_good;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Where a queued hook event belongs.
pub enum Project {
    /// The checkout's project slug, or `None` when the folder has no project.
    Resolved(Option<String>),
    /// The server rejected this checkout's project: its events stay queued.
    Held,
    /// Code Journal is not active for this checkout: its events are discarded.
    Inactive,
}

/// Checkout identities resolved during one delivery run. A rejection that concerns one
/// checkout holds only its events; a failure that concerns every event stops the run.
#[derive(Default)]
pub struct Identities {
    resolved: HashMap<String, Option<String>>,
    rejected: HashSet<String>,
    first_rejection: Option<(String, anyhow::Error)>,
    held: HashSet<PathBuf>,
}

impl Identities {
    pub fn project(&mut self, api: &Api, tenant: &str, checkout: &str) -> Result<Project> {
        if self.rejected.contains(checkout) {
            return Ok(Project::Held);
        }
        if let Some(slug) = self.resolved.get(checkout) {
            return Ok(Project::Resolved(slug.clone()));
        }
        match hook_project::resolve(api, tenant, Path::new(checkout)) {
            Ok(slug) => {
                self.resolved.insert(checkout.to_owned(), slug.clone());
                Ok(Project::Resolved(slug))
            }
            Err(error)
                if error
                    .downcast_ref::<hook_project::InactiveCheckout>()
                    .is_some() =>
            {
                Ok(Project::Inactive)
            }
            Err(error) if rejected_for_good(&error) => {
                self.rejected.insert(checkout.to_owned());
                self.first_rejection
                    .get_or_insert_with(|| (checkout.to_owned(), error));
                Ok(Project::Held)
            }
            Err(error) => Err(error),
        }
    }

    /// Keeps a queued event file out of the rest of this run.
    pub fn hold(&mut self, file: PathBuf) {
        self.held.insert(file);
    }

    pub fn holds(&self, file: &Path) -> bool {
        self.held.contains(file)
    }

    /// The first rejection, naming its checkout and how many events stay queued.
    pub fn rejection(self) -> Option<anyhow::Error> {
        let (checkout, error) = self.first_rejection?;
        Some(error.context(format!(
            "{} hook event(s) stay queued because the server rejected the project of {checkout}",
            self.held.len()
        )))
    }
}
