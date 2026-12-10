//! Where cj keeps its files. An absolute XDG folder set in the environment wins on every
//! platform, as it already does on Linux; otherwise each platform uses its own convention:
//! the XDG defaults on Linux, Application Support on macOS and AppData on Windows.
use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::path::{Path, PathBuf};

const NAME: &str = "codejournal";

/// The folder that holds `config.json`.
pub fn config() -> Result<PathBuf> {
    let native = native()?.config_dir().to_path_buf();
    Ok(choose(xdg("XDG_CONFIG_HOME"), native, |folder| {
        folder.join("config.json").exists()
    }))
}

/// The private folder for queues, caches, sessions and other local state.
pub fn state() -> Result<PathBuf> {
    let project = native()?;
    let native = project
        .state_dir()
        .unwrap_or_else(|| project.data_local_dir())
        .to_path_buf();
    Ok(choose(xdg("XDG_STATE_HOME"), native, |_| false))
}

fn native() -> Result<ProjectDirs> {
    ProjectDirs::from("com", "illegalstudio", NAME).context("cannot find the home directory")
}

fn xdg(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join(NAME))
}

/// The XDG folder when set, unless it is still empty and `keep` says the platform folder in
/// use before XDG was honored outside Linux must stay, so an upgrade keeps the existing login.
fn choose(xdg: Option<PathBuf>, native: PathBuf, keep: impl Fn(&Path) -> bool) -> PathBuf {
    match xdg {
        Some(xdg) if xdg == native || xdg.exists() || !keep(&native) => xdg,
        _ => native,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_xdg_folder_wins_unless_an_existing_platform_folder_must_stay() {
        let root = tempfile::tempdir().unwrap();
        let native = root
            .path()
            .join("Application Support/com.illegalstudio.codejournal");
        let xdg = root.path().join("config/codejournal");
        assert_eq!(choose(None, native.clone(), Path::exists), native);
        assert_eq!(choose(Some(xdg.clone()), native.clone(), Path::exists), xdg);
        std::fs::create_dir_all(&native).unwrap();
        assert_eq!(
            choose(Some(xdg.clone()), native.clone(), Path::exists),
            native
        );
        assert_eq!(choose(Some(xdg.clone()), native.clone(), |_| false), xdg);
        std::fs::create_dir_all(&xdg).unwrap();
        assert_eq!(choose(Some(xdg.clone()), native, Path::exists), xdg);
    }
}
