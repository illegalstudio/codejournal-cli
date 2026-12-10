//! Creates cj's private state folders inside the state root that `app_dirs` resolves.
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

/// The private folder that holds every kind of local state, created when missing.
pub fn root() -> Result<PathBuf> {
    let root = crate::app_dirs::state()?;
    private(&root)?;
    Ok(root)
}

/// A named private folder inside the state root, such as `outbox` or `sessions`.
pub fn directory(name: &str) -> Result<PathBuf> {
    let directory = root()?.join(name);
    private(&directory)?;
    Ok(directory)
}

fn private(directory: &Path) -> Result<()> {
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}
