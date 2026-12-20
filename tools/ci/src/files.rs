//! Reading and writing files of a checkout whose contents a pull request
//! chooses: nothing is written through a symlink.

use std::fs;
use std::path::{Component, Path, PathBuf};

pub fn text(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text.replace("\r\n", "\n"))
}

/// `path` below `root`, refusing parts that leave it and symlinks on the way.
pub fn below(root: &Path, path: &str) -> Result<PathBuf, String> {
    let mut at = root.to_path_buf();
    for part in Path::new(path).components() {
        let Component::Normal(name) = part else {
            return Err(format!("{path}: expected a path inside the folder"));
        };
        at.push(name);
        if fs::symlink_metadata(&at).is_ok_and(|data| data.is_symlink()) {
            return Err(format!("{path}: refusing a symlink"));
        }
    }
    Ok(at)
}

/// Writes `bytes` to `path` below `root`, with the folders it needs.
pub fn write(root: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let target = below(root, path)?;
    let fail = |e| format!("{}: {e}", target.display());
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder).map_err(fail)?;
    }
    fs::write(&target, bytes).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_in_the_folder() {
        let root = Path::new("root");
        assert_eq!(below(root, "a/b").unwrap(), root.join("a/b"));
        for path in ["../a", "a/../../b", "/a"] {
            assert!(below(root, path).is_err(), "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_symlink() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let file = outside.path().join("poses.json");
        fs::write(&file, "old").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("art")).unwrap();
        std::os::unix::fs::symlink(&file, root.path().join("poses.json")).unwrap();
        for path in ["art/poses.json", "art/new/poses.json", "poses.json"] {
            let error = write(root.path(), path, b"new").unwrap_err();
            assert!(error.contains("symlink"), "{error}");
        }
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
    }
}
