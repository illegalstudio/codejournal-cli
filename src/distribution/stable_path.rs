//! The path agent hooks should call: one that a package-manager upgrade keeps pointing at the
//! newest cj instead of the version folder that the upgrade replaces.
use anyhow::Result;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The running cj through its version-independent link when one resolves to this same binary.
pub fn hook_binary() -> Result<PathBuf> {
    Ok(stable(std::env::current_exe()?.canonicalize()?))
}

fn stable(binary: PathBuf) -> PathBuf {
    candidate(&binary)
        .filter(|link| link.canonicalize().is_ok_and(|target| target == binary))
        .unwrap_or(binary)
}

/// mise keeps `installs/<tool>/latest`; Homebrew keeps `opt/<formula>` beside its `Cellar`.
fn candidate(binary: &Path) -> Option<PathBuf> {
    let parts: Vec<&OsStr> = binary.iter().collect();
    let marker = parts
        .iter()
        .rposition(|part| *part == "installs" || *part == "Cellar")?;
    let (prefix, rest) = parts.split_at(marker);
    let [marker, tool, _version, inside @ ..] = rest else {
        return None;
    };
    if inside.is_empty() {
        return None;
    }
    let mut path: PathBuf = prefix.iter().collect();
    if *marker == "Cellar" {
        path.extend(["opt", &tool.to_string_lossy()]);
    } else {
        path.extend([*marker, *tool, OsStr::new("latest")]);
    }
    path.extend(inside);
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_managed_binaries_use_their_version_independent_link() {
        let mise = "/home/example/.local/share/mise/installs/github-illegalstudio-codejournal-cli";
        assert_eq!(
            candidate(Path::new(&format!("{mise}/0.1.4/cj"))),
            Some(PathBuf::from(format!("{mise}/latest/cj")))
        );
        assert_eq!(
            candidate(Path::new(
                "/opt/homebrew/Cellar/codejournal-cli/0.1.4/bin/cj"
            )),
            Some(PathBuf::from("/opt/homebrew/opt/codejournal-cli/bin/cj"))
        );
        assert_eq!(candidate(Path::new("/home/example/.local/bin/cj")), None);
        assert_eq!(candidate(Path::new("/srv/installs/tool/cj")), None);
    }

    #[cfg(unix)]
    #[test]
    fn only_a_link_to_the_running_version_replaces_its_path() {
        let root = tempfile::tempdir().unwrap();
        let installs = root.path().canonicalize().unwrap().join("installs/tool");
        for version in ["1.0.0", "2.0.0"] {
            std::fs::create_dir_all(installs.join(version)).unwrap();
            std::fs::write(installs.join(version).join("cj"), "").unwrap();
        }
        std::os::unix::fs::symlink("2.0.0", installs.join("latest")).unwrap();
        let current = installs.join("2.0.0/cj");
        assert_eq!(stable(current), installs.join("latest/cj"));
        let older = installs.join("1.0.0/cj");
        assert_eq!(stable(older.clone()), older);
    }
}
