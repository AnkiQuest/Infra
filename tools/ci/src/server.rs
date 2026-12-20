//! Copies AnkiQuest-Server's JSON data (API examples, shared fixtures) into
//! the folders a client's tests read. Nothing is pinned: the tests run
//! against a server branch, `master` unless another is named. The files are
//! read as data only; no server code runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::config::Pair;
use crate::files;

const SERVER: &str = "https://github.com/AnkiQuest/AnkiQuest-Server.git";

pub const BRANCH: &str = "master";

/// Where the data comes from.
pub enum Source {
    /// A branch, tag or commit of the server repository.
    Ref(String),
    /// A server checkout.
    Checkout(PathBuf),
}

pub fn fetch(root: &Path, pairs: &[Pair], source: &Source) -> Result<(), String> {
    if pairs.is_empty() {
        return Err("the repository lists no server_data".to_owned());
    }
    let name = match source {
        Source::Checkout(server) => return copy(root, server, pairs),
        Source::Ref(name) => checked(name)?,
    };

    // A shallow, sparse clone, removed again at the end.
    let clone = tempfile::tempdir().map_err(|e| e.to_string())?;
    let git = |args: &[&str]| git(clone.path(), args);
    let target = [
        "--filter=blob:none",
        "--no-checkout",
        "--quiet",
        "--depth",
        "1",
    ];
    git(&[&["clone"], &target[..], &[SERVER, "."]].concat())?;
    git(&[
        "fetch",
        "--quiet",
        "--depth",
        "1",
        "--filter=blob:none",
        "origin",
        name,
    ])?;
    let mut sparse = vec!["sparse-checkout", "set"];
    sparse.extend(pairs.iter().map(|pair| pair.from.as_str()));
    git(&sparse)?;
    git(&["checkout", "--quiet", "FETCH_HEAD"])?;
    copy(root, clone.path(), pairs)?;
    let commit = git(&["rev-parse", "HEAD"])?;
    println!("AnkiQuest-Server {name} at {}", commit.trim());
    Ok(())
}

/// `name`, if it can't be read as a git option.
fn checked(name: &str) -> Result<&str, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._/-".contains(c);
    if !name.starts_with(|c: char| c.is_ascii_alphanumeric()) || !name.chars().all(plain) {
        return Err("invalid server ref".to_owned());
    }
    Ok(name)
}

fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output();
    let output = output.map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {}: {}", args.join(" "), error.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Replaces the JSON files of each folder with the server's.
fn copy(root: &Path, server: &Path, pairs: &[Pair]) -> Result<(), String> {
    // Read and check everything first, so a broken checkout changes nothing.
    let mut data = Vec::new();
    for pair in pairs {
        data.push((
            pair,
            files::below(root, &pair.to)?,
            read(server, pair, pairs)?,
        ));
    }
    for (pair, folder, found) in data {
        fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", pair.to))?;
        for (name, path) in listing(&folder)? {
            if !pair.keep.contains(&name) {
                fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        for (name, bytes) in found {
            files::write(&folder, &name, &bytes)?;
        }
    }
    Ok(())
}

/// The server's JSON files of `pair`, each parsed to fail early.
fn read(server: &Path, pair: &Pair, pairs: &[Pair]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut found = Vec::new();
    for (name, path) in listing(&server.join(&pair.from))? {
        if pair.skip.contains(&name) {
            continue;
        }
        if pairs.iter().any(|pair| pair.keep.contains(&name)) {
            return Err(format!("{name}: server data must not replace it"));
        }
        // A symlink could point outside the checkout.
        if !fs::symlink_metadata(&path).is_ok_and(|data| data.is_file()) {
            return Err(format!("{}: not a regular file", path.display()));
        }
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_slice::<Value>(&bytes).map_err(|e| format!("{name}: {e}"))?;
        found.push((name, bytes));
    }
    if found.is_empty() {
        return Err(format!("{}: no JSON files", pair.from));
    }
    Ok(found)
}

/// The JSON entries directly in `folder`.
fn listing(folder: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let fail = |e| format!("{}: {e}", folder.display());
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
            found.push((name, entry.path()));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    /// A server checkout and a client with a catalog of its own.
    fn repositories() -> (TempDir, TempDir) {
        let server = tempfile::tempdir().unwrap();
        let client = tempfile::tempdir().unwrap();
        for (root, path, text) in [
            (&server, "examples/profile.json", "{\"xp\": 5}\n"),
            (&server, "examples/README.md", "notes"),
            (&server, "fixtures/clients.json", "{}"),
            (&client, "api/names.json", "[1]"),
            (&client, "api/gone.json", "{}"),
            (&client, "api/keep.txt", "kept"),
        ] {
            files::write(root.path(), path, text.as_bytes()).unwrap();
        }
        (server, client)
    }

    fn run(server: &TempDir, client: &TempDir) -> Result<(), String> {
        let config = "
server_data:
  - {from: examples, to: api, keep: [names.json]}
  - {from: fixtures, to: rules, skip: [companion_poses.json]}";
        let pairs = crate::config::parse(config).unwrap().server_data;
        let source = Source::Checkout(server.path().into());
        fetch(client.path(), &pairs, &source)
    }

    fn names(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_copy_takes_the_exact_bytes_and_keeps_the_catalog() {
        let (server, client) = repositories();
        run(&server, &client).unwrap();
        let api = client.path().join("api");
        assert_eq!(names(&api), ["keep.txt", "names.json", "profile.json"]);
        let text = |name| fs::read_to_string(api.join(name)).unwrap();
        assert_eq!(text("profile.json"), "{\"xp\": 5}\n");
        assert_eq!(text("names.json"), "[1]");
        assert_eq!(names(&client.path().join("rules")), ["clients.json"]);
    }

    #[test]
    fn a_file_another_source_has_is_left_out_and_its_old_copy_removed() {
        let (server, client) = repositories();
        let poses = "companion_poses.json";
        fs::write(server.path().join("fixtures").join(poses), "{}").unwrap();
        files::write(client.path(), &format!("rules/{poses}"), b"stale").unwrap();
        run(&server, &client).unwrap();
        assert_eq!(names(&client.path().join("rules")), ["clients.json"]);
    }

    #[test]
    fn bad_empty_or_replacing_data_changes_nothing() {
        for (path, text, error) in [
            ("fixtures/clients.json", Some("not json"), "clients.json"),
            ("fixtures/clients.json", None, "no JSON files"),
            ("examples/names.json", Some("{}"), "must not replace"),
            ("fixtures/names.json", Some("{}"), "must not replace"),
        ] {
            let (server, client) = repositories();
            match text {
                Some(text) => fs::write(server.path().join(path), text).unwrap(),
                None => fs::remove_file(server.path().join(path)).unwrap(),
            }
            assert!(run(&server, &client).unwrap_err().contains(error), "{path}");
            let api = client.path().join("api");
            assert_eq!(names(&api), ["gone.json", "keep.txt", "names.json"]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_refused_on_both_sides() {
        use std::os::unix::fs::symlink;

        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret.json");
        fs::write(&secret, "{}").unwrap();

        let (server, client) = repositories();
        let link = server.path().join("examples/link.json");
        symlink(&secret, &link).unwrap();
        assert!(run(&server, &client).unwrap_err().contains("regular file"));
        fs::remove_file(link).unwrap();

        symlink(outside.path(), client.path().join("rules")).unwrap();
        assert!(run(&server, &client).unwrap_err().contains("symlink"));
        assert!(secret.exists());
    }

    #[test]
    fn a_ref_cannot_be_an_option() {
        assert!(checked("feature/coordinated-change").is_ok());
        for name in ["--upload-pack=x", "master\nref=other", ""] {
            assert!(checked(name).is_err(), "{name}");
        }
    }
}
