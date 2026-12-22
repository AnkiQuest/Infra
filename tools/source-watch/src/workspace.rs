// SPDX-License-Identifier: AGPL-3.0-or-later

//! The checkout a pin is moved in: git and cargo, in one directory.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::github::{DraftPull, DraftState};
use crate::history_review::{self, HistoryProposal, Revision};
use crate::source_port::{self, Proposal};
use crate::watched::{Apply, Entry};

/// The evidence for advancing a branch. All pushes are fast-forwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Push {
    /// The open pull request's branch: the commit goes on top.
    Update,
    /// A new proposal. Any existing tip must already be in the base.
    Replace,
    /// The latest pull request merged this exact tip, possibly by squash.
    Merged(String),
    /// A separately prepared source history. Push this exact commit with its index untouched.
    Source(String),
}

impl Push {
    pub(crate) fn proposal(base: &str, prior: Option<DraftPull>) -> Result<Self, String> {
        let Some(prior) = prior else {
            return Ok(Self::Replace);
        };
        let url = prior.url;
        if prior.base != base {
            return Err(format!(
                "{url} targets a different branch, leaving it alone"
            ));
        }
        match prior.state {
            DraftState::Closed => Err(format!("{url} was closed without merging, reopen it")),
            DraftState::Open => Err(format!("{url} is now open, retry the job")),
            DraftState::Merged => {
                if !source_port::revision(&prior.head) {
                    return Err(format!("invalid merged revision for {url}"));
                }
                Ok(Self::Merged(prior.head))
            }
        }
    }
}

pub trait Workspace {
    /// Checks out `branch` of `repo`, replacing the last checkout.
    fn checkout(&self, repo: &str, branch: &str) -> Result<(), String>;
    fn read(&self, path: &str) -> Result<String, String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    /// Rewrites Cargo.lock for `package`'s new pin.
    fn lock(&self, package: &str) -> Result<(), String>;
    /// Commits every change, if any, and pushes HEAD to `branch`.
    fn push(&self, branch: &str, message: &str, push: Push) -> Result<(), String>;

    fn source_history(
        &self,
        gh: &dyn crate::github::GitHub,
        entry: &Entry,
        revision: &Revision<'_>,
    ) -> Result<HistoryProposal, String>;

    fn source_head(&self, branch: &str) -> Result<Option<String>, String>;
    fn checkout_commit(&self, sha: &str) -> Result<(), String>;
    fn source_port(
        &self,
        gh: &dyn crate::github::GitHub,
        entry: &Entry,
        reviewed: &str,
        tip: &str,
        apply: Apply,
    ) -> Result<Proposal, String>;
}

/// The committer of the job's commits, as in the sync job.
const NAME: &str = "github-actions[bot]";
const EMAIL: &str = "41898282+github-actions[bot]@users.noreply.github.com";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Donor,
    Target,
}

/// All Git operations use a named repository role, including Git's lazy object reads.
pub(crate) struct Git<'a> {
    dir: &'a Path,
    role: Role,
}

impl<'a> Git<'a> {
    pub(crate) fn new(dir: &'a Path, role: Role) -> Self {
        Self { dir, role }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new("git");
        cmd.current_dir(self.dir).args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "--no-replace-objects",
            "--literal-pathspecs",
        ]);
        if self.role == Role::Donor {
            cmd.args([
                "-c",
                "credential.helper=",
                "-c",
                "credential.https://github.com.helper=",
            ])
            .env_remove("GH_TOKEN")
            .env_remove("GITHUB_TOKEN")
            .env_remove("FALLBACK_TOKEN")
            .env("GIT_TERMINAL_PROMPT", "0");
        }
        cmd.args(args);
        cmd
    }

    pub(crate) fn output(&self, args: &[&str], input: Option<&[u8]>) -> Result<Output, String> {
        Self::run(self.command(args), input)
    }

    pub(crate) fn has_promisor(&self) -> Result<bool, String> {
        let out = self.output(&["config", "--get-regexp", r"^remote\..*\.promisor$"], None)?;
        match out.status.code() {
            Some(0) => Ok(String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|line| line.split_whitespace().last() == Some("true"))),
            Some(1) => Ok(false),
            _ => Err("could not determine whether the donor lazily fetches blobs".into()),
        }
    }

    fn require_blob_filter(&self) -> Result<(), String> {
        // Check the protocol advertisement before fetching. Git otherwise
        // falls back to a full fetch when a server lacks filter support.
        let mut cmd = self.command(&["-c", "protocol.version=2", "ls-remote", "--heads", "source"]);
        cmd.env("GIT_TRACE_PACKET", "1");
        let out = cmd.output().map_err(|e| e.to_string())?;
        if !out.status.success()
            || !String::from_utf8_lossy(&out.stderr).lines().any(|line| {
                line.split_once("< fetch=")
                    .is_some_and(|(_, features)| features.split_whitespace().any(|f| f == "filter"))
            })
        {
            return Err(
                "donor did not advertise filtered Git fetches; source history was not fetched"
                    .into(),
            );
        }
        Ok(())
    }

    fn run(mut cmd: Command, input: Option<&[u8]>) -> Result<Output, String> {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        if input.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.spawn().map_err(|e| format!("git: {e}"))?;
        if let Some(input) = input {
            child
                .stdin
                .take()
                .ok_or("git stdin unavailable")?
                .write_all(input)
                .map_err(|e| e.to_string())?;
        }
        child.wait_with_output().map_err(|e| format!("git: {e}"))
    }

    fn stdout(out: Output, command: &str) -> Result<Vec<u8>, String> {
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(format!(
                "git {command}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    pub(crate) fn bytes(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
        Self::stdout(
            self.output(args, input)?,
            args.first().copied().unwrap_or_default(),
        )
    }

    pub(crate) fn value(&self, args: &[&str]) -> Result<String, String> {
        Ok(String::from_utf8(self.bytes(args, None)?)
            .map_err(|e| e.to_string())?
            .trim()
            .to_owned())
    }

    /// Find candidate watcher records in protected master history. Anyone can
    /// set this committer name. Only use the matches to skip source already
    /// accepted by master, never to authorize adding new content.
    pub(crate) fn watcher_log(
        &self,
        range: &str,
        trailer: &str,
        format: &str,
    ) -> Result<String, String> {
        self.value(&[
            "log",
            "--no-show-signature",
            "--fixed-strings",
            &format!("--committer={NAME} <{EMAIL}>"),
            &format!("--grep={trailer}"),
            &format!("--format={format}"),
            range,
            "--",
        ])
    }

    pub(crate) fn commit_tree(
        &self,
        tree: &str,
        parents: &[String],
        message: &str,
        author: Option<(&str, &str)>,
        date: &str,
    ) -> Result<String, String> {
        let mut args = vec![
            "-c",
            "i18n.commitEncoding=UTF-8",
            "-c",
            "commit.gpgSign=false",
            "commit-tree",
            tree,
        ];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        args.extend(["-F", "-"]);
        let mut cmd = self.command(&args);
        let (author_name, author_email) = author.unwrap_or((NAME, EMAIL));
        cmd.env("GIT_AUTHOR_NAME", author_name)
            .env("GIT_AUTHOR_EMAIL", author_email)
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_NAME", NAME)
            .env("GIT_COMMITTER_EMAIL", EMAIL)
            .env("GIT_COMMITTER_DATE", date);
        let out = Self::stdout(Self::run(cmd, Some(message.as_bytes()))?, "commit-tree")?;
        Ok(String::from_utf8(out)
            .map_err(|e| e.to_string())?
            .trim()
            .to_owned())
    }
}

/// A shallow clone in `dir`; git reads GH_TOKEN through gh's credential
/// helper (`gh auth setup-git` in the job). A sparse one has only `paths`.
pub struct Checkout {
    dir: PathBuf,
    paths: Vec<String>,
}

impl Checkout {
    pub fn new(dir: PathBuf) -> Checkout {
        Checkout {
            dir,
            paths: Vec::new(),
        }
    }

    /// A blob-less clone with only these files at the root checked out.
    pub fn sparse(dir: PathBuf, paths: &[&str]) -> Checkout {
        let paths = paths.iter().map(|p| format!("/{p}")).collect();
        Checkout { dir, paths }
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<(), String> {
        let out = Command::new(program)
            .current_dir(&self.dir)
            .args(args)
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        Err(format!(
            "{program} {}: {}",
            args.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }

    fn git(&self, args: &[&str]) -> Result<(), String> {
        Git::new(&self.dir, Role::Target)
            .bytes(args, None)
            .map(|_| ())
    }

    fn fetch_donor(&self, entry: &Entry, reviewed: &str, tip: &str) -> Result<PathBuf, String> {
        source_port::validate(&entry.source, reviewed, tip)?;
        let path = self
            .dir
            .with_extension(format!("{}.donor", entry.source.replace('/', "-")));
        fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let source = Git::new(&path, Role::Donor);
        source.bytes(&["init", "-q", "--bare"], None)?;
        source.bytes(
            &[
                "config",
                "remote.source.url",
                &format!("https://github.com/{}.git", entry.source),
            ],
            None,
        )?;
        source.bytes(
            &["config", "remote.source.pushurl", "disabled://read-only"],
            None,
        )?;
        source.bytes(&["config", "remote.source.promisor", "true"], None)?;
        source.bytes(
            &["config", "remote.source.partialclonefilter", "blob:none"],
            None,
        )?;
        source.require_blob_filter()?;
        source.bytes(
            &[
                "fetch",
                "-q",
                "--filter=blob:none",
                "--no-recurse-submodules",
                "--no-tags",
                "source",
                reviewed,
                tip,
            ],
            None,
        )?;
        Ok(path)
    }

    // A branch without an open PR can still contain unreviewed changes.
    // Only the exact head of a merged PR can supply missing squash ancestry.
    fn predecessor(
        &self,
        branch: &str,
        base: &str,
        proposal: &Push,
    ) -> Result<Option<String>, String> {
        if matches!(proposal, Push::Update) {
            return Ok(None);
        }
        let Some(tip) = self.source_head(branch)? else {
            return Ok(None);
        };
        let held = || format!("keeping {branch} at {tip}, check its unmerged work");
        let moved = matches!(proposal, Push::Merged(sha) if sha != &tip);
        if !source_port::revision(&tip) || moved {
            return Err(held());
        }

        let git = Git::new(&self.dir, Role::Target);
        let ancestry = git.output(&["merge-base", "--is-ancestor", &tip, base], None)?;
        if ancestry.status.success() {
            return Ok(None);
        }
        if !matches!(proposal, Push::Merged(_)) {
            return Err(held());
        }

        // Sparse clones may have only the latest base commit.
        if !git
            .output(&["cat-file", "-e", &tip], None)?
            .status
            .success()
        {
            self.git(&["fetch", "--no-tags", "--depth=1", "origin", &tip])?;
        }
        Ok(Some(tip))
    }

    fn publish(&self, branch: &str, prior: Option<String>) -> Result<(), String> {
        let head = if let Some(tip) = prior {
            let git = Git::new(&self.dir, Role::Target);
            let tree = git.value(&["rev-parse", "HEAD^{tree}"])?;
            let date = git.value(&["show", "-s", "--format=%cI", "HEAD"])?;
            git.commit_tree(
                &tree,
                &["HEAD".into(), tip],
                "chore(sync): retain the previous merged proposal\n",
                None,
                &date,
            )?
        } else {
            "HEAD".into()
        };

        // A competing independent commit makes the push fail. Never retry
        // a rejected push against a different tip.
        let refspec = format!("{head}:refs/heads/{branch}");
        self.git(&["push", "-q", "origin", &refspec])
    }

    /// The sync and backend jobs already made their own commit.
    pub(crate) fn propose(
        &self,
        base: &str,
        branch: &str,
        prior: Option<DraftPull>,
    ) -> Result<(), String> {
        if base == branch {
            return Err("a proposal cannot target its own base".into());
        }
        let push = Push::proposal(base, prior)?;
        let prior = self.predecessor(branch, &format!("refs/heads/{base}"), &push)?;
        self.publish(branch, prior)
    }

    /// Whether the work tree differs from HEAD.
    fn changed(&self) -> Result<bool, String> {
        Ok(!Git::new(&self.dir, Role::Target)
            .bytes(&["status", "--porcelain"], None)?
            .is_empty())
    }
}

impl Workspace for Checkout {
    fn source_history(
        &self,
        gh: &dyn crate::github::GitHub,
        entry: &Entry,
        revision: &Revision<'_>,
    ) -> Result<HistoryProposal, String> {
        let target = Git::new(&self.dir, Role::Target);
        if !source_port::revision(revision.base) {
            return Err("invalid protected target revision".into());
        }
        if target.value(&["rev-parse", "--is-shallow-repository"])? == "true" {
            self.git(&[
                "fetch",
                "-q",
                "--no-tags",
                "--no-recurse-submodules",
                "--unshallow",
                "origin",
                revision.base,
            ])?;
        } else {
            self.git(&[
                "fetch",
                "-q",
                "--no-tags",
                "--no-recurse-submodules",
                "origin",
                revision.base,
            ])?;
        }
        self.git(&["checkout", "-q", "--detach", revision.base])?;
        let path = self.fetch_donor(entry, revision.from, revision.tip)?;
        history_review::prepare(
            &Git::new(&path, Role::Donor),
            &target,
            revision,
            &source_port::Filter {
                source: &entry.source,
                apply: Apply::Tree,
                github: Some(gh),
            },
        )
    }

    fn source_head(&self, branch: &str) -> Result<Option<String>, String> {
        let refs = Git::new(&self.dir, Role::Target).value(&[
            "ls-remote",
            "--refs",
            "origin",
            &format!("refs/heads/{branch}"),
        ])?;
        Ok(refs.split_whitespace().next().map(str::to_owned))
    }

    fn checkout_commit(&self, sha: &str) -> Result<(), String> {
        if !source_port::revision(sha) {
            return Err("invalid target parent revision".into());
        }
        self.git(&["fetch", "--no-tags", "--depth=1", "origin", sha])?;
        self.git(&["checkout", "-q", "--detach", sha])
    }

    fn source_port(
        &self,
        gh: &dyn crate::github::GitHub,
        entry: &Entry,
        reviewed: &str,
        tip: &str,
        apply: Apply,
    ) -> Result<Proposal, String> {
        let path = self.fetch_donor(entry, reviewed, tip)?;
        let source = Git::new(&path, Role::Donor);
        source_port::prepare(
            &source,
            &Git::new(&self.dir, Role::Target),
            reviewed,
            tip,
            &source_port::Filter {
                source: &entry.source,
                apply,
                github: Some(gh),
            },
        )
    }

    fn checkout(&self, repo: &str, branch: &str) -> Result<(), String> {
        let _ = fs::remove_dir_all(&self.dir);
        fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let url = format!("https://github.com/{repo}.git");
        let args = ["clone", "-q", "--depth", "1", "--branch", branch, &url, "."];
        if self.paths.is_empty() {
            return self.git(&args);
        }
        let sparse = ["--filter=blob:none", "--sparse"];
        self.git(&[&args[..6], &sparse, &args[6..]].concat())?;
        let mut set = vec!["sparse-checkout", "set", "--no-cone"];
        set.extend(self.paths.iter().map(String::as_str));
        self.git(&set)
    }

    fn read(&self, path: &str) -> Result<String, String> {
        fs::read_to_string(self.dir.join(path)).map_err(|e| format!("{path}: {e}"))
    }

    /// Replaces the file, so a symlink there becomes a file.
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let file = self.dir.join(path);
        let _ = fs::remove_file(&file);
        fs::write(file, text).map_err(|e| format!("{path}: {e}"))
    }

    fn lock(&self, package: &str) -> Result<(), String> {
        self.run("cargo", &["update", "-q", "-p", package])
    }

    fn push(&self, branch: &str, message: &str, push: Push) -> Result<(), String> {
        if let Push::Source(sha) = &push {
            if !source_port::revision(sha) {
                return Err("invalid prepared history".into());
            }
            return self.git(&[
                "push",
                "-q",
                "origin",
                &format!("{sha}:refs/heads/{branch}"),
            ]);
        }
        let prior = self.predecessor(branch, "HEAD", &push)?;
        let name = format!("user.name={NAME}");
        let email = format!("user.email={EMAIL}");
        let commit = ["-c", &name, "-c", &email, "commit", "-q", "-m", message];
        if self.changed()? {
            // New files too: a repository may lack the file the job adds
            self.git(&["add", "-A"])?;
            self.git(&commit)?;
        }

        self.publish(branch, prior)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FALLBACK: &str = "agents-sync";

    /// The real Workspace, with a bare local remote. No GitHub writes.
    struct Fixture {
        root: PathBuf,
        remote: PathBuf,
        checkout: Checkout,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("source-watch-branch-{}-{name}", std::process::id()));
            let remote = root.join("remote.git");
            let work = root.join("work");
            for dir in [&remote, &work] {
                fs::create_dir_all(dir).unwrap();
            }
            Git::new(&remote, Role::Target)
                .bytes(&["init", "-q", "--bare", "-b", "master"], None)
                .unwrap();
            let git = Git::new(&work, Role::Target);
            git.bytes(&["init", "-q", "-b", "master"], None).unwrap();
            git.bytes(&["remote", "add", "origin", remote.to_str().unwrap()], None)
                .unwrap();

            let checkout = Checkout::new(work);
            checkout.write("AGENTS.md", "old rules\n").unwrap();
            checkout.push("master", "base", Push::Update).unwrap();
            Self {
                root,
                remote,
                checkout,
            }
        }

        fn git(&self, args: &[&str]) {
            self.checkout.git(args).unwrap();
        }

        fn head(&self, branch: &str) -> String {
            Git::new(&self.remote, Role::Target)
                .value(&["rev-parse", &format!("refs/heads/{branch}")])
                .unwrap()
        }

        /// A fallback branch with a real published update.
        fn publish(&self) {
            self.git(&["checkout", "-q", "-b", FALLBACK]);
            self.checkout.write("AGENTS.md", "old proposal\n").unwrap();
            self.checkout
                .push(FALLBACK, "proposal", Push::Update)
                .unwrap();
            self.git(&["checkout", "-q", "master"]);
        }

        fn accept(&self) {
            self.git(&["merge", "-q", "--ff-only", FALLBACK]);
            self.checkout
                .push("master", "accepted", Push::Update)
                .unwrap();
        }

        fn replace(&self) -> Result<(), String> {
            self.checkout.write("AGENTS.md", "new rules\n").unwrap();
            self.checkout.push(FALLBACK, "new proposal", Push::Replace)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn previous(head: String, state: DraftState) -> DraftPull {
        DraftPull {
            base: "master".into(),
            url: "prior".into(),
            head,
            state,
        }
    }

    #[test]
    fn closed_work_stays_held() {
        let f = Fixture::new("closed");
        for branch in ["sync/owner/repo", "backend-bump"] {
            let prior = previous(f.head("master"), DraftState::Closed);
            let result = f.checkout.propose("master", branch, Some(prior));
            assert!(result.unwrap_err().contains("closed without merging"));
            assert_eq!(f.checkout.source_head(branch).unwrap(), None);
        }
    }

    #[test]
    fn only_a_matching_merge_can_restart() {
        let f = Fixture::new("prior");
        f.publish();
        let original = f.head(FALLBACK);
        let mut wrong_base = previous(original.clone(), DraftState::Merged);
        wrong_base.base = "other".into();
        for prior in [
            wrong_base,
            previous(original.clone(), DraftState::Open),
            previous(f.head("master"), DraftState::Merged),
        ] {
            let result = f.checkout.propose("master", FALLBACK, Some(prior));
            assert!(result.is_err());
            assert_eq!(f.head(FALLBACK), original);
        }
    }

    #[test]
    fn squash_restart_keeps_both_tips() {
        let f = Fixture::new("squash");
        f.publish();
        let old = f.head(FALLBACK);
        f.git(&["merge", "-q", "--squash", FALLBACK]);
        f.checkout.push("master", "squash", Push::Update).unwrap();
        let base = f.head("master");
        assert_ne!(base, old);

        // A squash leaves a different commit on the default branch.
        f.git(&["checkout", "-q", "-b", "next"]);
        f.checkout.write("new.txt", "next\n").unwrap();
        f.checkout.push("next", "next", Push::Update).unwrap();
        let prior = previous(old.clone(), DraftState::Merged);
        f.checkout.propose("master", FALLBACK, Some(prior)).unwrap();

        let remote = Git::new(&f.remote, Role::Target);
        let rev = |name| remote.value(&["rev-parse", name]).unwrap();
        assert_eq!(rev("agents-sync^1"), f.head("next"));
        assert_eq!(rev("agents-sync^2"), old);
        assert_eq!(rev("agents-sync^{tree}"), rev("next^{tree}"));
        assert_eq!(f.head("master"), base);
    }

    #[test]
    fn concurrent_push_wins() {
        let f = Fixture::new("competing");
        f.publish();
        f.accept();
        let work = &f.checkout;
        let prior = work.predecessor(FALLBACK, "HEAD", &Push::Replace).unwrap();

        f.git(&["checkout", "-q", FALLBACK]);
        work.write("review.txt", "late\n").unwrap();
        work.push(FALLBACK, "late", Push::Update).unwrap();
        let late = f.head(FALLBACK);

        f.git(&["checkout", "-q", "master"]);
        work.write("candidate.txt", "candidate\n").unwrap();
        work.push("candidate", "candidate", Push::Update).unwrap();
        assert!(work.publish(FALLBACK, prior).is_err());
        assert_eq!(f.head(FALLBACK), late);
    }

    #[test]
    fn replace_preserves_unmerged_work() {
        let f = Fixture::new("unmerged");
        f.publish();
        let original = f.head(FALLBACK);

        let result = f.replace();
        assert_eq!(
            f.head(FALLBACK),
            original,
            "no open pull request does not justify deleting unmerged commits"
        );
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn replace_preserves_a_newer_ref() {
        let f = Fixture::new("newer-ref");
        f.publish();
        f.accept();
        let observed = f.head(FALLBACK);

        // A new update arrives after the earlier merged ref was observed.
        f.git(&["checkout", "-q", FALLBACK]);
        f.checkout.write("review.txt", "unmerged work\n").unwrap();
        f.checkout
            .push(FALLBACK, "reviewer's changes", Push::Update)
            .unwrap();
        let newer = f.head(FALLBACK);
        assert_ne!(observed, newer);
        f.git(&["checkout", "-q", "master"]);

        let result = f.replace();
        assert_eq!(f.head(FALLBACK), newer);
        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn replace_advances_an_already_merged_ref() {
        let f = Fixture::new("merged");
        f.publish();
        f.accept();
        let accepted = f.head(FALLBACK);

        f.replace().unwrap();
        assert_ne!(f.head(FALLBACK), accepted);
        assert_eq!(
            f.head(FALLBACK),
            Git::new(&f.checkout.dir, Role::Target)
                .value(&["rev-parse", "HEAD"])
                .unwrap()
        );
    }

    #[test]
    fn replace_creates_a_missing_ref() {
        let f = Fixture::new("missing");
        f.replace().unwrap();
        assert_eq!(
            f.head(FALLBACK),
            Git::new(&f.checkout.dir, Role::Target)
                .value(&["rev-parse", "HEAD"])
                .unwrap()
        );
    }
}
