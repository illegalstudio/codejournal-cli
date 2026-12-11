//! Repositories where the user declined Code Journal, remembered on this machine only. Each
//! decline is an empty marker named after a digest of the server, workspace and repository,
//! so nothing about the repository reaches the server or appears in the file name.

use crate::checkout_identity::Checkout;
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

/// The origin remote identifies a repository across clones; worktrees share their main checkout.
fn identity(checkout: &Checkout) -> String {
    checkout
        .origin
        .clone()
        .unwrap_or_else(|| checkout.anchor.display().to_string())
}

fn marker(server: &str, tenant: &str, checkout: &Checkout) -> Result<PathBuf> {
    let key = Sha256::digest(format!("{server}\0{tenant}\0{}", identity(checkout)).as_bytes());
    Ok(crate::state_dirs::directory("declined")?.join(format!("{key:x}")))
}

pub fn is_declined(server: &str, tenant: &str, checkout: &Checkout) -> bool {
    marker(server, tenant, checkout).is_ok_and(|path| path.exists())
}

pub fn decline(server: &str, tenant: &str, checkout: &Checkout) -> Result<()> {
    Ok(fs::write(marker(server, tenant, checkout)?, b"")?)
}

pub fn clear(server: &str, tenant: &str, checkout: &Checkout) -> Result<()> {
    match fs::remove_file(marker(server, tenant, checkout)?) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
