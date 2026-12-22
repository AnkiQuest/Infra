// SPDX-License-Identifier: AGPL-3.0-or-later
//! Adopts a third-party AnkiDroid app as an AnkiQuest fork.
//!
//! fork-adopt fork <owner/repo> --app <Name> --work <dir> [--purpose <text>] [--gradle-dir <dir>] [--apply]
//! fork-adopt register <owner/repo> --purpose <text> --infra <Infra checkout> [--gradle-dir <dir>] [--apply]
//!
//! A Flutter app (root `pubspec.yaml` and `android/`) is found without flags.
//!
//! Without `--apply` nothing changes on GitHub: the fork's branch and the Infra
//! branch are prepared locally for review, and every write is printed.

mod edits;
mod fork;
mod licence;
mod render;
mod run;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fork::{Build, Fork, ORG};
use run::{Effect, Mode, run};

const CI_BRANCH: &str = "ankiquest-ci";
const MASTER: &str = "master";

const USAGE: &str = "usage:
  fork-adopt fork <owner/repo> --app <Name> --work <dir> [--gradle-dir <dir>] [--apply]
  fork-adopt register <owner/repo> --purpose <text> --infra <Infra checkout> [--gradle-dir <dir>] [--apply]";

/// The parsed command line.
struct Args {
    command: String,
    upstream: String,
    mode: Mode,
    app: Option<String>,
    purpose: Option<String>,
    work: Option<PathBuf>,
    infra: Option<PathBuf>,
    gradle_dir: Option<String>,
}

fn parse() -> Result<Args, String> {
    let mut raw = std::env::args().skip(1);
    let command = raw.next().ok_or(USAGE)?;
    let upstream = raw.next().ok_or(USAGE)?;
    if upstream.matches('/').count() != 1 {
        return Err(format!("{upstream}: expected owner/repo"));
    }
    let mut args = Args {
        command,
        upstream,
        mode: Mode::DryRun,
        app: None,
        purpose: None,
        work: None,
        infra: None,
        gradle_dir: None,
    };
    while let Some(flag) = raw.next() {
        if flag == "--apply" {
            args.mode = Mode::Apply;
            continue;
        }
        let value = raw.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--app" => args.app = Some(value),
            "--purpose" => args.purpose = Some(value),
            "--work" => args.work = Some(value.into()),
            "--infra" => args.infra = Some(value.into()),
            "--gradle-dir" => args.gradle_dir = Some(value),
            _ => return Err(format!("unknown flag {flag}\n{USAGE}")),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    let result = parse().and_then(|args| match args.command.as_str() {
        "fork" => adopt(&args),
        "register" => register(&args),
        _ => Err(USAGE.into()),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("fork-adopt: {e}");
            ExitCode::FAILURE
        }
    }
}

fn gh(mode: Mode, effect: Effect, args: &[&str]) -> Result<String, String> {
    run(mode, effect, Path::new("."), "gh", args)
}

fn git(mode: Mode, effect: Effect, dir: &Path, args: &[&str]) -> Result<String, String> {
    run(mode, effect, dir, "git", args)
}

/// Reads upstream from GitHub and settles our licence. Stops when a person
/// has to decide it.
fn describe(args: &Args, build: Build) -> Result<Fork, String> {
    let info = gh(
        Mode::Apply,
        Effect::Read,
        &[
            "api",
            &format!("repos/{}", args.upstream),
            "--jq",
            ".default_branch, .name, (.license.spdx_id // \"none\")",
        ],
    )?;
    let mut lines = info.lines();
    let upstream_branch = lines.next().unwrap_or_default().to_string();
    let repo = lines.next().unwrap_or_default().to_string();
    let upstream_spdx = lines.next().unwrap_or_default().to_string();
    let ours = licence::ours(&upstream_spdx).ok_or(format!(
        "upstream's licence is {upstream_spdx}: hill decides whether and under what licence to fork it"
    ))?;
    Ok(Fork {
        upstream: args.upstream.clone(),
        upstream_branch,
        upstream_spdx,
        app: args.app.clone().unwrap_or_else(|| repo.clone()),
        repo,
        build,
        purpose: args.purpose.clone().unwrap_or_default(),
        ours,
    })
}

/// Moves upstream's licence text to `LICENSES/` when the fork's `LICENSE` is
/// the AGPL.
fn move_upstream_licence(clone: &Path, spdx: &str) -> Result<(), String> {
    let target = render::upstream_licence(spdx);
    if target == "LICENSE" {
        return Ok(());
    }
    let source = [
        "LICENSE",
        "LICENSE.txt",
        "LICENSE.md",
        "LICENCE",
        "LICENCE.txt",
        "LICENCE.md",
        "COPYING",
    ]
    .iter()
    .map(|name| clone.join(name))
    .find(|path| path.is_file())
    .ok_or("upstream's licence file isn't at the root: move its text to LICENSES/ by hand")?;
    check_target(clone, &target)?;
    let target = clone.join(target);
    if source.is_symlink() || target.exists() {
        return Err("expected an ordinary licence file and a new destination".into());
    }
    fs::create_dir_all(clone.join("LICENSES")).map_err(|e| e.to_string())?;
    fs::rename(&source, &target).map_err(|e| format!("{}: {e}", source.display()))?;
    git(
        Mode::Apply,
        Effect::Read,
        clone,
        &[
            "add",
            "--",
            &source.to_string_lossy(),
            &target.to_string_lossy(),
        ],
    )?;
    Ok(())
}

/// How the clone builds: `--gradle-dir` if given, Flutter with a root
/// `pubspec.yaml` and an `android/` folder, else the folder with `gradlew`.
fn find_build(clone: &Path, gradle_dir: &Option<String>) -> Result<Build, String> {
    if let Some(dir) = gradle_dir {
        return Ok(Build::Gradle(dir.clone()));
    }
    if clone.join("pubspec.yaml").is_file() && clone.join("android").is_dir() {
        return Ok(Build::Flutter);
    }
    find_gradle(clone).map(Build::Gradle)
}

/// How upstream builds, read from GitHub: `--gradle-dir` if given, Flutter
/// with a root `pubspec.yaml`, else Gradle at the root.
fn upstream_build(args: &Args) -> Result<Build, String> {
    if let Some(dir) = &args.gradle_dir {
        return Ok(Build::Gradle(dir.clone()));
    }
    let names = gh(
        Mode::Apply,
        Effect::Read,
        &[
            "api",
            &format!("repos/{}/contents", args.upstream),
            "--jq",
            ".[].name",
        ],
    )?;
    if names.lines().any(|name| name == "pubspec.yaml") {
        return Ok(Build::Flutter);
    }
    Ok(Build::Gradle(".".into()))
}

/// The folder holding `gradlew`: the root, or one level down.
fn find_gradle(clone: &Path) -> Result<String, String> {
    if clone.join("gradlew").is_file() {
        return Ok(".".into());
    }
    let mut found: Vec<String> = fs::read_dir(clone)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|entry| entry.path().join("gradlew").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err("no gradlew found: pass --gradle-dir".into()),
        _ => Err(format!(
            "several gradlew folders ({}): pass --gradle-dir",
            found.join(", ")
        )),
    }
}

/// Reject links in the checkout before reading a notice or writing a file.
fn check_target(clone: &Path, relative: &str) -> Result<(), String> {
    let mut path = clone.to_owned();
    for part in Path::new(relative).components() {
        let std::path::Component::Normal(name) = part else {
            return Err(format!("invalid generated path: {relative}"));
        };
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => {
                return Err(format!("refusing symlink: {}", path.display()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(())
}

fn write_new(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    fs::File::create_new(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// A dry run prepares a new clone. Applying it must use the exact clean
/// branch reviewed in that directory, without resetting or rebuilding it.
fn prepare(args: &Args, fork: &mut Fork, work: &Path) -> Result<PathBuf, String> {
    let clone = work.join(&fork.repo);
    let clone = clone.as_path();
    let url = format!("https://github.com/{}.git", fork.upstream);
    let body = work.join(format!("{}-pr.md", fork.repo));
    let message = work.join(format!("{}-commit.txt", fork.repo));
    let stamp = work.join(format!("{}-head.txt", fork.repo));
    let local = |args: &[&str]| git(Mode::Apply, Effect::Read, clone, args);
    if fs::symlink_metadata(clone).is_ok() {
        if args.mode != Mode::Apply || clone.is_symlink() || !clone.is_dir() {
            return Err("use a fresh work directory for the dry run".into());
        }
        let git_dir = clone.join(".git");
        if git_dir.is_symlink() || !git_dir.is_dir() || body.is_symlink() || stamp.is_symlink() {
            return Err("expected a prepared fork checkout and review files".into());
        }
        fork.build = find_build(clone, &args.gradle_dir)?;
        let head = fs::read_to_string(&stamp).map_err(|e| e.to_string())?;
        if local(&["config", "--get-all", "remote.origin.url"])? != url
            || local(&["symbolic-ref", "--short", "HEAD"])? != CI_BRANCH
            || local(&["rev-parse", "HEAD"])? != head
            || !local(&["status", "--porcelain", "--untracked-files=all"])?.is_empty()
            || fs::read_to_string(&body).map_err(|e| e.to_string())? != render::fork_pr(fork)
        {
            return Err("prepared checkout or review changed, use fresh work".into());
        }
        return Ok(body);
    }

    fs::create_dir(clone).map_err(|e| format!("{}: {e}", clone.display()))?;
    git(
        Mode::Apply,
        Effect::Read,
        work,
        &["clone", "--quiet", "--single-branch", &url, &fork.repo],
    )?;
    fork.build = find_build(clone, &args.gradle_dir)?;
    git(
        Mode::Apply,
        Effect::Read,
        clone,
        &[
            "checkout",
            "--quiet",
            "-b",
            CI_BRANCH,
            &format!("origin/{}", fork.upstream_branch),
        ],
    )?;
    let files = render::files(fork);
    for (path, _) in &files {
        check_target(clone, path)?;
    }
    move_upstream_licence(clone, &fork.upstream_spdx)?;
    for (path, mut text) in files {
        let target = clone.join(&path);
        if target.exists() {
            if path == "NOTICE" {
                // Apache-2.0 section 4(d): upstream's NOTICE stays
                let upstream = fs::read_to_string(&target).map_err(|e| format!("{path}: {e}"))?;
                text = format!("{}\n\n\n{text}", upstream.trim_end());
            } else {
                println!("replaces upstream's {path}: review the diff");
            }
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&target, text).map_err(|e| format!("{path}: {e}"))?;
        local(&["add", "--", &path])?;
    }
    write_new(&message, &render::fork_commit(fork))?;
    local(&["commit", "--quiet", "--file", &message.to_string_lossy()])?;
    write_new(&body, &render::fork_pr(fork))?;
    write_new(&stamp, &local(&["rev-parse", "HEAD"])?)?;
    Ok(body)
}

/// Creates the fork, sets it up like the other forks and opens the CI pull request.
fn adopt(args: &Args) -> Result<(), String> {
    let mode = args.mode;
    // Absolute: git runs inside the clone and reads the commit message from here.
    let work = args.work.clone().ok_or("--work <dir> is required")?;
    let work = std::path::absolute(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    // The build is settled from the clone below.
    let mut fork = describe(args, Build::Gradle(".".into()))?;
    let full = fork.full();
    let body = prepare(args, &mut fork, &work)?;
    let clone = work.join(&fork.repo);

    // The fork, unless it exists already
    let exists = gh(
        Mode::Apply,
        Effect::Read,
        &["api", &format!("repos/{full}"), "--jq", ".fork"],
    )
    .is_ok();
    if !exists {
        gh(
            mode,
            Effect::Write,
            &[
                "repo",
                "fork",
                &fork.upstream,
                "--org",
                ORG,
                "--clone=false",
                "--default-branch-only",
            ],
        )?;
    }
    if fork.upstream_branch != MASTER {
        let rename = format!("repos/{full}/branches/{}/rename", fork.upstream_branch);
        let current = gh(
            Mode::Apply,
            Effect::Read,
            &["api", &format!("repos/{full}"), "--jq", ".default_branch"],
        );
        if current.as_deref() != Ok(MASTER) {
            gh(
                mode,
                Effect::Write,
                &["api", "-X", "POST", &rename, "-f", "new_name=master"],
            )?;
        }
    }

    // Repository settings shared by every fork
    let repo_api = format!("repos/{full}");
    gh(
        mode,
        Effect::Write,
        &[
            "api",
            "-X",
            "PATCH",
            &repo_api,
            "-F",
            "allow_squash_merge=true",
            "-F",
            "allow_merge_commit=true",
            "-F",
            "allow_rebase_merge=false",
            "-F",
            "delete_branch_on_merge=true",
            "-F",
            "has_issues=false",
            "-f",
            "squash_merge_commit_title=COMMIT_OR_PR_TITLE",
            "-f",
            "squash_merge_commit_message=COMMIT_MESSAGES",
        ],
    )?;
    gh(
        mode,
        Effect::Write,
        &[
            "api",
            "-X",
            "PUT",
            &format!("{repo_api}/actions/permissions"),
            "-F",
            "enabled=true",
            "-f",
            "allowed_actions=all",
        ],
    )?;
    gh(
        mode,
        Effect::Write,
        &[
            "api",
            "-X",
            "PUT",
            &format!("{repo_api}/actions/permissions/workflow"),
            "-f",
            "default_workflow_permissions=read",
            "-F",
            "can_approve_pull_request_reviews=false",
        ],
    )?;

    // Push and open the pull request
    let remote = format!("https://github.com/{full}.git");
    git(
        mode,
        Effect::Write,
        &clone,
        &["push", &remote, &format!("{CI_BRANCH}:{CI_BRANCH}")],
    )?;
    gh(
        mode,
        Effect::Write,
        &[
            "pr",
            "create",
            "--repo",
            &full,
            "--base",
            MASTER,
            "--head",
            CI_BRANCH,
            "--title",
            "ci: add AnkiQuest CI, Nix, Dependabot and nightly builds",
            "--body-file",
            &body.to_string_lossy(),
        ],
    )?;

    println!(
        "prepared: {} (branch {CI_BRANCH}), PR body {}",
        clone.display(),
        body.display()
    );
    println!(
        "licence: upstream {}, ours {}; build: {:?}",
        fork.upstream_spdx,
        fork.ours.spdx(),
        fork.build
    );
    println!(
        "hill: give {full} the secrets COMPANION_RELEASE_KEYSTORE and COMPANION_RELEASE_KEY_PASSWORD, and add it to the repositories FORK_SYNC_TOKEN can write to"
    );
    println!(
        "hill: enable Dependabot version updates, off on every new fork: https://github.com/{full}/settings/security_analysis"
    );
    Ok(())
}

/// The languages GitHub counts in upstream, of those an Android app uses.
fn languages(upstream: &str) -> Result<String, String> {
    const ANDROID: &[&str] = &["Kotlin", "Java", "C++", "Rust"];
    let all = gh(
        Mode::Apply,
        Effect::Read,
        &[
            "api",
            &format!("repos/{upstream}/languages"),
            "--jq",
            "to_entries | sort_by(-.value) | .[].key",
        ],
    )?;
    let found: Vec<&str> = all.lines().filter(|l| ANDROID.contains(l)).collect();
    Ok(match found.as_slice() {
        [] => "Upstream's languages".into(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    })
}

/// A file as `origin/master` has it.
fn at_master(dev: &Path, path: &str) -> Result<String, String> {
    let text = git(
        Mode::Apply,
        Effect::Read,
        dev,
        &["show", &format!("origin/{MASTER}:{path}")],
    )?;
    Ok(text + "\n")
}

/// Registers the fork in Infra: sync, agents and the shared rules.
fn register(args: &Args) -> Result<(), String> {
    let mode = args.mode;
    let dev = args
        .infra
        .clone()
        .ok_or("--infra <Infra checkout> is required")?;
    if args.purpose.is_none() {
        return Err("--purpose is required: one sentence on what the app does".into());
    }
    let fork = describe(args, upstream_build(args)?)?;
    let branch = format!("feat/fork-{}", fork.repo.to_lowercase());
    git(
        Mode::Apply,
        Effect::Read,
        &dev,
        &["fetch", "--quiet", "origin", MASTER],
    )?;

    // Every edit first, so a fork that is registered already changes nothing
    let shared = at_master(&dev, "agents/shared.md")?;
    let last = edits::third_party(&shared)?
        .pop()
        .ok_or("the third-party list is empty")?;
    let repo_md = format!("agents/repos/{}.md", fork.repo);
    let agents_yml = ".github/workflows/agents.yml";
    let changed = [
        (
            "sync/forks.json",
            edits::forks_json(&at_master(&dev, "sync/forks.json")?, &fork, &last)?,
        ),
        (
            "sync/README.md",
            edits::sync_readme(&at_master(&dev, "sync/README.md")?, &fork, &last)?,
        ),
        (
            agents_yml,
            edits::agents_targets(&at_master(&dev, agents_yml)?, &fork, &last)?,
        ),
        ("agents/shared.md", edits::shared(&shared, &fork, &last)?),
        (
            repo_md.as_str(),
            render::agents_section(&fork, &languages(&fork.upstream)?),
        ),
    ];

    // A branch from master with the edits, committed
    git(
        Mode::Apply,
        Effect::Read,
        &dev,
        &[
            "checkout",
            "--quiet",
            "-b",
            &branch,
            &format!("origin/{MASTER}"),
        ],
    )?;
    for (path, text) in &changed {
        fs::write(dev.join(path), text).map_err(|e| format!("{path}: {e}"))?;
        git(Mode::Apply, Effect::Read, &dev, &["add", "--", path])?;
    }
    let message = dev.join(".git/fork-adopt-commit.txt");
    fs::write(&message, render::register_commit(&fork)).map_err(|e| e.to_string())?;
    git(
        Mode::Apply,
        Effect::Read,
        &dev,
        &["commit", "--quiet", "--file", &message.to_string_lossy()],
    )?;
    let body = dev.join(".git/fork-adopt-pr.md");
    fs::write(&body, render::register_pr(&fork)).map_err(|e| e.to_string())?;

    // Push and open the pull request
    git(
        mode,
        Effect::Write,
        &dev,
        &["push", "--set-upstream", "origin", &branch],
    )?;
    let title = format!("feat(agents): add {}", fork.full());
    let dev_repo = format!("{ORG}/Infra");
    gh(
        mode,
        Effect::Write,
        &[
            "pr",
            "create",
            "--repo",
            &dev_repo,
            "--base",
            MASTER,
            "--head",
            &branch,
            "--title",
            &title,
            "--body-file",
            &body.to_string_lossy(),
        ],
    )?;
    println!(
        "prepared: {} on {branch}, PR body {}",
        dev.display(),
        body.display()
    );
    Ok(())
}
