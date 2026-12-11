use crate::{api::Api, checkout_identity};
use anyhow::Result;
use std::path::Path;

pub fn resolve(api: &Api, tenant: &str, path: &Path) -> Result<Option<String>> {
    let Some(checkout) = checkout_identity::at(path, 0) else {
        return match crate::project_folder::registered_at(api, tenant, path) {
            crate::project_folder::Scope::Named(slug) => Ok(Some(slug)),
            crate::project_folder::Scope::Unknown => {
                anyhow::bail!("could not resolve the hook's project folder; events remain queued")
            }
            _ => Ok(None),
        };
    };
    // Events only exist for checkouts whose project the user activated; nothing is created here.
    if let Some(slug) = crate::project_activation::cached(api, tenant, &checkout) {
        return Ok(Some(slug));
    }
    match crate::project_activation::lookup(api, tenant, &checkout)? {
        Some(slug) => Ok(Some(slug)),
        None => Err(InactiveCheckout.into()),
    }
}

/// The checkout has no project, so its queued events are discarded instead of delivered.
#[derive(Debug)]
pub struct InactiveCheckout;

impl std::fmt::Display for InactiveCheckout {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Code Journal is not active for this checkout")
    }
}

impl std::error::Error for InactiveCheckout {}
