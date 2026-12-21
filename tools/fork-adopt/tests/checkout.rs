// SPDX-License-Identifier: AGPL-3.0-or-later

//! Exercise adoption with local repositories and a read-only GitHub stub.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const UPSTREAM: &str = "example/Cards";
const URL: &str = "https://github.com/example/Cards.git";

struct Scratch {
    root: PathBuf,
    source: PathBuf,
    clone: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("fork-adopt-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let source = root.join("upstream");
        let clone = root.join("Cards");
        fs::create_dir(&source).unwrap();
        git(&source, &["init", "-q", "-b", "master"]);
        fs::write(source.join("LICENSE"), "example licence\n").unwrap();
        fs::write(source.join("gradlew"), "gradle\n").unwrap();
        git(&source, &["add", "--all"]);
        git(&source, &["commit", "-q", "-m", "upstream: start"]);

        let bin = root.join("bin");
        fs::create_dir(&bin).unwrap();
        let gh = bin.join("gh");
        fs::write(
            &gh,
            "#!/bin/sh\ncase \"$*\" in\n\
             'api repos/example/Cards --jq '*) printf 'master\\nCards\\nMIT\\n' ;;\n\
             'api repos/AnkiQuest/Cards --jq .fork') echo true ;;\n\
             *) exit 99 ;;\nesac\n",
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();

        Self {
            root,
            source,
            clone,
        }
    }

    fn clone(&self) {
        git(
            &self.root,
            &["clone", "-q", self.source.to_str().unwrap(), "Cards"],
        );
        git(&self.clone, &["remote", "set-url", "origin", URL]);
    }

    fn adopt(&self) -> Output {
        self.run(&[])
    }

    fn run(&self, flags: &[&str]) -> Output {
        let paths = std::env::join_paths(
            std::iter::once(self.root.join("bin"))
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();

        // Only local Git transport is available. The stub accepts only reads
        // and stops the application test at the first attempted API write.
        env(&mut Command::new(env!("CARGO_BIN_EXE_fork-adopt")))
            .current_dir(&self.root)
            .env("PATH", paths)
            .env("GIT_CONFIG_COUNT", "1")
            .env(
                "GIT_CONFIG_KEY_0",
                format!("url.{}.insteadOf", self.source.display()),
            )
            .env("GIT_CONFIG_VALUE_0", URL)
            .args(["fork", UPSTREAM, "--app", "Cards", "--work"])
            .arg(&self.root)
            .args(flags)
            .output()
            .unwrap()
    }

    fn snapshot(&self) -> [String; 4] {
        [
            git(&self.clone, &["symbolic-ref", "HEAD"]),
            git(&self.clone, &["show-ref"]),
            git(&self.clone, &["status", "--porcelain"]),
            git(&self.clone, &["ls-files", "--stage"]),
        ]
    }

    fn assert_refused(&self, before: &[String; 4], out: &Output) {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(&self.snapshot(), before, "{stdout}\n{stderr}");
        assert!(!out.status.success(), "{stdout}");
        assert!(
            !stdout.contains("would run:"),
            "remote operation reached: {stdout}"
        );
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn env(cmd: &mut Command) -> &mut Command {
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ALLOW_PROTOCOL", "file")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.org")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.org")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = env(Command::new("git").current_dir(dir).args(args))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn existing_branch_is_untouched() {
    let s = Scratch::new("existing-branch");
    s.clone();
    git(&s.clone, &["checkout", "-q", "-b", "ankiquest-ci"]);
    fs::write(s.clone.join("prior.txt"), "keep\n").unwrap();
    git(&s.clone, &["add", "prior.txt"]);
    git(&s.clone, &["commit", "-q", "-m", "prior adoption"]);
    git(&s.clone, &["checkout", "-q", "master"]);

    let before = s.snapshot();
    let out = s.adopt();
    s.assert_refused(&before, &out);
}

#[test]
fn dirty_checkout_is_untouched() {
    let s = Scratch::new("dirty");
    s.clone();
    fs::write(s.clone.join("unrelated.txt"), "keep\n").unwrap();
    let before = s.snapshot();
    let out = s.adopt();
    s.assert_refused(&before, &out);
    assert_eq!(
        fs::read_to_string(s.clone.join("unrelated.txt")).unwrap(),
        "keep\n"
    );
}

#[test]
fn mismatched_origin_is_untouched() {
    let s = Scratch::new("origin");
    s.clone();
    git(
        &s.clone,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/example/Other.git",
        ],
    );
    let before = s.snapshot();
    let out = s.adopt();
    s.assert_refused(&before, &out);
}

#[test]
fn generated_leaf_does_not_follow_symlink() {
    let s = Scratch::new("leaf");
    let sentinel = s.root.join("sentinel");
    fs::write(&sentinel, "outside\n").unwrap();
    symlink(&sentinel, s.source.join("flake.nix")).unwrap();
    git(&s.source, &["add", "flake.nix"]);
    git(&s.source, &["commit", "-q", "-m", "upstream: link flake"]);
    s.clone();
    let before = s.snapshot();
    let out = s.adopt();
    assert_eq!(fs::read_to_string(&sentinel).unwrap(), "outside\n");
    s.assert_refused(&before, &out);
}

#[test]
fn generated_parent_does_not_follow_symlink() {
    let s = Scratch::new("parent");
    let outside = s.root.join("outside");
    fs::create_dir(&outside).unwrap();
    let sentinel = outside.join("ankiquest-ci.yml");
    fs::write(&sentinel, "outside\n").unwrap();
    fs::create_dir(s.source.join(".github")).unwrap();
    symlink(&outside, s.source.join(".github/workflows")).unwrap();
    git(&s.source, &["add", ".github"]);
    git(
        &s.source,
        &["commit", "-q", "-m", "upstream: link workflows"],
    );
    s.clone();
    let before = s.snapshot();
    let out = s.adopt();
    assert_eq!(fs::read_to_string(&sentinel).unwrap(), "outside\n");
    s.assert_refused(&before, &out);
}

#[test]
fn clean_fresh_clone_is_prepared() {
    let s = Scratch::new("fresh");
    let out = s.adopt();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        git(&s.clone, &["symbolic-ref", "--short", "HEAD"]),
        "ankiquest-ci\n"
    );
    assert_eq!(git(&s.clone, &["status", "--porcelain"]), "");
    let files = git(
        &s.clone,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "origin/master",
            "HEAD",
        ],
    );
    assert_eq!(
        files,
        ".github/dependabot.yml\n.github/workflows/ankiquest-ci.yml\n\
         .github/workflows/ankiquest-zizmor.yml\n.github/workflows/nightly.yml\n\
         .github/zizmor.yml\nLICENSE\nLICENSES/MIT.txt\nNOTICE\nflake.lock\nflake.nix\n"
    );
}

#[test]
fn fresh_clone_refuses_link_before_remote_writes() {
    let s = Scratch::new("fresh-link");
    let sentinel = s.root.join("sentinel");
    fs::write(&sentinel, "outside\n").unwrap();
    symlink(&sentinel, s.source.join("flake.nix")).unwrap();
    git(&s.source, &["add", "flake.nix"]);
    git(&s.source, &["commit", "-q", "-m", "upstream: link flake"]);
    let out = s.adopt();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("refusing symlink"));
    assert!(!String::from_utf8_lossy(&out.stdout).contains("would run:"));
    assert_eq!(fs::read_to_string(&sentinel).unwrap(), "outside\n");
}

#[test]
fn apply_checks_the_prepared_commit_before_the_first_write() {
    let s = Scratch::new("apply");
    assert!(s.adopt().status.success());
    let before = s.snapshot();
    let out = s.run(&["--apply"]);
    // The local stub refuses this first write. Nothing may rebuild the branch.
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("gh api -X PATCH"));
    assert_eq!(s.snapshot(), before);

    fs::write(s.clone.join("prior.txt"), "keep\n").unwrap();
    git(&s.clone, &["add", "prior.txt"]);
    git(&s.clone, &["commit", "-q", "-m", "unreviewed"]);
    let changed = s.snapshot();
    let out = s.run(&["--apply"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("prepared checkout"));
    s.assert_refused(&changed, &out);
}
