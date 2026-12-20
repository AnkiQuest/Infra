//! Assets of the Art release `ankiquest-art.json` pins, downloaded from the
//! repository the pin names. A pin from before it named one means
//! AnkiQuest-Art. A repository without a pin gets the latest release.

use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{files, zip};

pub const PIN: &str = "ankiquest-art.json";

/// The repository of a pin that names none: AnkiQuest-Art published every
/// release before the pin named its repository.
const DEFAULT_REPOSITORY: &str = "AnkiQuest/AnkiQuest-Art";

/// The pin file the latest release publishes.
const LATEST: &str =
    "https://github.com/AnkiQuest/ankiquest.github.io/releases/latest/download/ankiquest-art.json";

/// The organisation every release repository belongs to.
const OWNER: &str = "AnkiQuest";

/// One retry survives a dropped connection, a 5xx or an expired redirect; a
/// wrong pin (4xx) fails at once.
const ATTEMPTS: u32 = 2;

const HTTP_OK: u16 = 200;
const HTTP_SERVER_ERROR: u16 = 500;

/// Length of a SHA-256 in hexadecimal.
const SHA256_LEN: usize = 64;

/// A download's HTTP status and body; an error when the connection failed.
type Response = Result<(u16, Vec<u8>), String>;

/// Writes each pinned asset into `out` below `root`, unpacking zips. Every
/// asset is checked before anything is written.
pub fn stage(
    pin: &Path,
    root: &Path,
    out: &str,
    assets: &[String],
    mut download: impl FnMut(&str) -> Response,
) -> Result<(), String> {
    let text = match pin.exists() {
        true => files::text(pin)?.into_bytes(),
        false => fetch(LATEST, &mut download)?,
    };
    let pin: Value = serde_json::from_slice(&text).map_err(|e| format!("{PIN}: {e}"))?;
    let tag = tag(&pin)?;
    let repository = repository(&pin)?;
    let mut found = Vec::new();
    for name in assets {
        let expected = pinned(&pin, name)?;
        let bytes = fetch(
            &format!("https://github.com/{repository}/releases/download/{tag}/{name}"),
            &mut download,
        )?;
        let actual = sha256(&bytes);
        if actual != expected {
            return Err(format!(
                "{name}: SHA-256 {actual}, but {PIN} pins {expected}"
            ));
        }
        found.push((name, bytes));
    }

    // The pin may name a wrong asset, so JSON is parsed and every path checked.
    let mut writes = Vec::new();
    for (name, bytes) in &found {
        if name.ends_with(".zip") {
            writes.extend(zip::entries(bytes).map_err(|e| format!("{name}: {e}"))?);
            continue;
        }
        if name.ends_with(".json") {
            serde_json::from_slice::<Value>(bytes).map_err(|e| format!("{name}: {e}"))?;
        }
        writes.push(((*name).clone(), bytes.as_slice()));
    }

    // `out` is the caller's own argument and may be absolute; what is in it is not.
    let folder = match Path::new(out).is_absolute() {
        true => out.into(),
        false => files::below(root, out)?,
    };
    for (path, _) in &writes {
        if path.contains(['\\', ':']) {
            return Err(format!("{path}: expected a path inside the folder"));
        }
        files::below(&folder, path)?;
    }
    for (path, bytes) in writes {
        files::write(&folder, &path, bytes)?;
    }
    println!("{repository} {tag}: {}", assets.join(", "));
    Ok(())
}

/// The pinned release's tag, `art-<n>`.
fn tag(pin: &Value) -> Result<&str, String> {
    let tag = pin["tag"].as_str().unwrap_or("");
    let number = tag.strip_prefix("art-").unwrap_or("");
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{PIN} names no AnkiQuest-Art release"));
    }
    Ok(tag)
}

/// The repository that published the pinned release: `AnkiQuest/<name>`, a
/// name GitHub allows, so the pin can't point a download anywhere else.
fn repository(pin: &Value) -> Result<&str, String> {
    let repository = match &pin["repository"] {
        Value::Null => DEFAULT_REPOSITORY,
        value => value.as_str().unwrap_or(""),
    };
    let name = repository
        .strip_prefix(OWNER)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or("");
    let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    if name.is_empty() || name.starts_with('.') || !name.bytes().all(allowed) {
        return Err(format!("{PIN} names an invalid repository {repository}"));
    }
    Ok(repository)
}

/// The SHA-256 `pin` has for `name`.
fn pinned<'a>(pin: &'a Value, name: &str) -> Result<&'a str, String> {
    let hash = pin["assets"][name].as_str().unwrap_or("");
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if hash.len() != SHA256_LEN || !hash.bytes().all(hex) {
        return Err(format!("{PIN} pins no SHA-256 for {name}"));
    }
    Ok(hash)
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn fetch(url: &str, download: &mut impl FnMut(&str) -> Response) -> Result<Vec<u8>, String> {
    let mut error = String::new();
    let mut request = url.to_owned();
    for _ in 0..ATTEMPTS {
        match download(&request) {
            Ok((HTTP_OK, bytes)) => return Ok(bytes),
            Ok((status, _)) => {
                error = format!("{url}: HTTP {status}");
                if status < HTTP_SERVER_ERROR {
                    return Err(error);
                }
            }
            Err(failed) => error = format!("{url}: {failed}"),
        }

        // GitHub answers 618 when a cached redirect leads to an expired
        // ticket; a new query gets a fresh redirect from the same release.
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        request = format!("{url}?refresh={}", now.map_or(0, |time| time.as_nanos()));
    }
    Err(error)
}

/// Downloads `url` with curl, which every runner and dev shell has.
pub fn curl(url: &str) -> Response {
    let folder = tempfile::tempdir().map_err(|e| e.to_string())?;
    let body = folder.path().join("body");
    let output = Command::new("curl")
        .args(["-sSL", "--proto", "=https", "-w", "%{http_code}", "-o"])
        .args([body.as_os_str(), url.as_ref()])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let status = String::from_utf8_lossy(&output.stdout);
    let status = status.trim().parse().map_err(|_| "curl: no HTTP status")?;
    Ok((status, std::fs::read(&body).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const POSES: &[u8] = b"{\"core\": [\"face\"]}\n";
    const URL: &str = "https://github.com/AnkiQuest/AnkiQuest-Art/releases/download/art-11/a.json";

    /// A repository that pins `name` with the hash of `bytes`.
    fn repository(tag: &str, name: &str, bytes: &[u8]) -> TempDir {
        let root = tempfile::tempdir().unwrap();
        let pin = serde_json::json!({ "tag": tag, "assets": { name: sha256(bytes) } });
        fs::write(root.path().join(PIN), pin.to_string()).unwrap();
        root
    }

    /// The result of staging `name`, and the URLs asked for.
    fn run(
        root: &TempDir,
        name: &str,
        responses: Vec<Response>,
    ) -> (Result<(), String>, Vec<String>) {
        let mut urls = Vec::new();
        let mut responses = responses.into_iter();
        let pin = root.path().join(PIN);
        let result = stage(&pin, root.path(), "art", &[name.to_owned()], |url| {
            urls.push(url.to_owned());
            responses.next().expect("one more download")
        });
        (result, urls)
    }

    fn written(root: &TempDir, name: &str) -> Option<Vec<u8>> {
        fs::read(root.path().join("art").join(name)).ok()
    }

    #[test]
    fn the_exact_bytes_of_the_pinned_release_are_written() {
        let root = repository("art-11", "a.json", POSES);
        let (result, urls) = run(&root, "a.json", vec![Ok((200, POSES.to_vec()))]);
        result.unwrap();
        assert_eq!(urls, [URL]);
        assert_eq!(written(&root, "a.json").unwrap(), POSES);
    }

    #[test]
    fn without_a_pin_the_latest_release_is_used() {
        let pinned = repository("art-11", "a.json", POSES);
        let latest = fs::read(pinned.path().join(PIN)).unwrap();
        let root = tempfile::tempdir().unwrap();
        let responses = vec![Ok((200, latest)), Ok((200, POSES.to_vec()))];
        let (result, urls) = run(&root, "a.json", responses);
        result.unwrap();
        assert_eq!(urls, [LATEST, URL]);
        assert_eq!(written(&root, "a.json").unwrap(), POSES);
    }

    #[test]
    fn other_bytes_are_never_written() {
        let root = repository("art-11", "a.json", POSES);
        let (result, _) = run(&root, "a.json", vec![Ok((200, b"{}".to_vec()))]);
        assert!(result.unwrap_err().contains("SHA-256"));
        assert_eq!(written(&root, "a.json"), None);
    }

    #[test]
    fn the_release_comes_from_the_repository_the_pin_names() {
        let root = tempfile::tempdir().unwrap();
        let write = |repository: &str| {
            let pin = serde_json::json!({
                "repository": repository,
                "tag": "art-24",
                "assets": { "a.json": sha256(POSES) },
            });
            fs::write(root.path().join(PIN), pin.to_string()).unwrap();
        };

        write("AnkiQuest/ankiquest.github.io");
        let (result, urls) = run(&root, "a.json", vec![Ok((200, POSES.to_vec()))]);
        result.unwrap();
        let moved =
            "https://github.com/AnkiQuest/ankiquest.github.io/releases/download/art-24/a.json";
        assert_eq!(urls, [moved]);

        for repository in [
            "Other/repo",
            "AnkiQuest/",
            "AnkiQuest/../x",
            "AnkiQuest/a?b",
        ] {
            write(repository);
            let (result, urls) = run(&root, "a.json", vec![]);
            assert!(
                result.unwrap_err().contains("invalid repository"),
                "{repository}"
            );
            assert!(urls.is_empty());
        }
    }

    #[test]
    fn a_pin_without_a_tag_or_hash_is_refused() {
        for tag in ["", "art-", "art-1/../x", "v1"] {
            let (result, _) = run(&repository(tag, "a.json", POSES), "a.json", vec![]);
            let error = result.unwrap_err();
            assert!(error.contains("no AnkiQuest-Art release"), "{tag}");
        }
        let (result, _) = run(&repository("art-1", "b.json", POSES), "a.json", vec![]);
        assert!(result.unwrap_err().contains("pins no SHA-256"));
    }

    #[test]
    fn a_transient_failure_is_retried_once_from_the_release() {
        let found = || Ok((200, POSES.to_vec()));
        for first in [
            Ok((503, vec![])),
            Ok((618, vec![])),
            Err("reset".to_owned()),
        ] {
            let root = repository("art-11", "a.json", POSES);
            let (result, urls) = run(&root, "a.json", vec![first, found()]);
            result.unwrap();
            assert_eq!(urls[0], URL);
            assert!(urls[1].starts_with(&format!("{URL}?refresh=")), "{urls:?}");
            assert_eq!(written(&root, "a.json").unwrap(), POSES);
        }
        let root = repository("art-11", "a.json", POSES);
        let expired = || Ok((618, vec![]));
        let (result, _) = run(&root, "a.json", vec![expired(), expired()]);
        assert!(result.unwrap_err().contains("HTTP 618"));
    }

    #[test]
    fn a_wrong_pin_fails_the_download_at_once() {
        let root = repository("art-11", "a.json", POSES);
        let (result, urls) = run(&root, "a.json", vec![Ok((404, POSES.to_vec()))]);
        assert!(result.unwrap_err().contains("HTTP 404"));
        assert_eq!(urls.len(), 1);
    }

    #[test]
    fn a_zip_is_unpacked() {
        let zip = zip::stored(&[("aki/face.png", 0o100_644, b"face")]);
        let root = repository("art-11", "a.zip", &zip);
        run(&root, "a.zip", vec![Ok((200, zip))]).0.unwrap();
        assert_eq!(written(&root, "aki/face.png").unwrap(), b"face");
    }

    #[test]
    fn a_zip_that_leaves_the_folder_writes_nothing() {
        for bad in ["../evil", "/evil", "a/../../evil", "..\\evil", "C:evil"] {
            let zip = zip::stored(&[("ok.png", 0o100_644, b"ok"), (bad, 0o100_644, b"evil")]);
            let root = repository("art-11", "a.zip", &zip);
            let (result, _) = run(&root, "a.zip", vec![Ok((200, zip))]);
            assert!(result.unwrap_err().contains("inside the folder"), "{bad}");
            assert_eq!(written(&root, "ok.png"), None);
        }
    }

    #[test]
    fn an_asset_that_is_not_json_is_refused() {
        let root = repository("art-11", "a.json", b"<html>");
        let (result, _) = run(&root, "a.json", vec![Ok((200, b"<html>".to_vec()))]);
        assert!(result.is_err());
        assert_eq!(written(&root, "a.json"), None);
    }
}
