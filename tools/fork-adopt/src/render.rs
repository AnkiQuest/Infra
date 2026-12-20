// SPDX-License-Identifier: AGPL-3.0-or-later
//! The files the tool writes: the fork's CI, Nix and Dependabot from
//! `templates/`, its licence texts and NOTICE, its `AGENTS.md` section and the pull request bodies.

use crate::fork::{Build, Fork, ORG};
use crate::licence::{self, Ours, Texts};

/// A template and where it goes in the fork.
const TEMPLATES: &[(&str, &str)] = &[
    (
        ".github/workflows/ankiquest-ci.yml",
        include_str!("../templates/ankiquest-ci.yml"),
    ),
    (
        ".github/workflows/ankiquest-zizmor.yml",
        include_str!("../templates/ankiquest-zizmor.yml"),
    ),
    (
        ".github/workflows/nightly.yml",
        include_str!("../templates/nightly.yml"),
    ),
    (
        ".github/zizmor.yml",
        include_str!("../templates/zizmor.yml"),
    ),
    (
        ".github/dependabot.yml",
        include_str!("../templates/dependabot.yml"),
    ),
    ("flake.nix", include_str!("../templates/flake.nix.in")),
    ("flake.lock", include_str!("../templates/flake.lock")),
];

const ASSISTED_BY: &str = "Assisted-by: Claude Opus 5.5";

/// Fills the `{{KEY}}` placeholders. Only these keys: the templates also
/// hold GitHub's `${{ ... }}` expressions, which stay as they are.
fn fill(template: &str, fork: &Fork) -> String {
    let dir = fork.build.dir();
    let rooted = if dir == "." { "" } else { dir };
    let parts = BuildParts::of(&fork.build);
    template
        .replace("{{SPDX}}", fork.ours.spdx())
        .replace("{{CI_WITH}}", &parts.ci_with)
        .replace("{{NIGHTLY_WITH}}", &parts.nightly_with)
        .replace("{{ECOSYSTEM}}", parts.ecosystem)
        .replace("{{BUILD_DIR_ROOTED}}", rooted)
        .replace("{{SHELL_NOTE}}", &parts.shell_note)
        .replace("{{SHELL}}", parts.shell)
        .replace("{{APP}}", &fork.app)
        .replace("{{REPO}}", &fork.repo)
}

/// The template text that differs between a Gradle and a Flutter app.
struct BuildParts {
    /// The `with:` lines of the shared android-ci call.
    ci_with: String,
    /// The `with:` lines of the shared android-release call, after `name`.
    nightly_with: String,
    /// Dependabot's ecosystem for the app's dependencies.
    ecosystem: &'static str,
    /// AnkiQuest/Infra's dev shell.
    shell: &'static str,
    /// The comment above the dev shell in `flake.nix`.
    shell_note: String,
}

impl BuildParts {
    fn of(build: &Build) -> Self {
        match build {
            Build::Gradle(dir) => BuildParts {
                ci_with: format!("      working-directory: {dir}"),
                nightly_with: format!(
                    "      working-directory: {dir}\n      gradle-args: -PabiSplits=true"
                ),
                ecosystem: "gradle",
                shell: "android",
                shell_note: [
                    "    # AnkiQuest/Infra's android shell: JBR 21 and the Android SDK with the",
                    "    # platforms and build tools of every AnkiQuest Android repository.",
                    &format!(
                        "    # Run Gradle from {dir}: nix develop -c sh -c 'cd {dir} && ./gradlew assembleDebug'"
                    ),
                ]
                .join("\n"),
            },
            Build::Flutter => BuildParts {
                ci_with: "      build: flutter".into(),
                nightly_with: "      build: flutter".into(),
                ecosystem: "pub",
                shell: "flutter",
                shell_note: [
                    "    # AnkiQuest/Infra's flutter shell: Flutter, JBR 21 and the Android SDK.",
                    "    # Run Flutter in it: nix develop -c flutter test",
                ]
                .join("\n"),
            },
        }
    }

    /// The commands the AGENTS.md section names under "Checks to run".
    fn checks(build: &Build) -> String {
        match build {
            Build::Gradle(dir) if dir == "." => "`./gradlew testDebugUnitTest lintDebug`".into(),
            Build::Gradle(dir) => format!("`./gradlew testDebugUnitTest lintDebug` in `{dir}/`"),
            Build::Flutter => "`flutter analyze` and `flutter test`".into(),
        }
    }

    /// What the fork's pull request asks of its Gradle build, if anything.
    fn needs(build: &Build) -> &'static str {
        match build {
            Build::Gradle(_) => {
                "- The app's Gradle build must accept `-PabiSplits=true` (see AnkiQuest/Infra `tools/fork-adopt`).\n"
            }
            Build::Flutter => "",
        }
    }
}

/// Every file the fork's `ankiquest-ci` branch adds, as (path, contents).
pub fn files(fork: &Fork) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = TEMPLATES
        .iter()
        .map(|(path, template)| (path.to_string(), fill(template, fork)))
        .collect();
    let paths: Vec<&str> = TEMPLATES.iter().map(|(path, _)| *path).collect();
    out.push(("NOTICE".into(), notice(fork, &paths)));
    match licence::texts(&fork.upstream_spdx) {
        Texts::AgplFork => out.push(("LICENSE".into(), licence::AGPL_TEXT.into())),
        Texts::AgplAdditions => out.push((AGPL_BESIDE.into(), licence::AGPL_TEXT.into())),
        Texts::Upstream => {}
    }
    out
}

/// Where the AGPL's text goes when `LICENSE` stays upstream's.
const AGPL_BESIDE: &str = "LICENSES/AGPL-3.0-or-later.txt";

/// Where upstream's licence text is in the fork.
pub fn upstream_licence(spdx: &str) -> String {
    match licence::texts(spdx) {
        Texts::AgplFork => format!("LICENSES/{spdx}.txt"),
        Texts::AgplAdditions | Texts::Upstream => "LICENSE".into(),
    }
}

fn notice(fork: &Fork, paths: &[&str]) -> String {
    let upstream_text = upstream_licence(&fork.upstream_spdx);
    let agpl_text = match licence::texts(&fork.upstream_spdx) {
        Texts::AgplAdditions => AGPL_BESIDE,
        Texts::AgplFork | Texts::Upstream => "LICENSE",
    };
    let licence = match fork.ours {
        Ours::Agpl => format!(
            "AnkiQuest's additions are licensed under the GNU Affero General Public\n\
License, version 3 or (at your option) any later version\n\
(AGPL-3.0-or-later); {agpl_text} has its text.\n\
\n\
The combined app is therefore distributed under AGPL-3.0-or-later; the\n\
upstream notices in {upstream_text} stay with upstream's files."
        ),
        Ours::Gpl2 => "Upstream is GPL-2.0 with no \"or later\" statement, so AGPL code can't be\n\
combined with it. AnkiQuest's additions are licensed under the GNU General\n\
Public License, version 2 or (at your option) any later version\n\
(GPL-2.0-or-later): https://www.gnu.org/licenses/old-licenses/gpl-2.0.html."
            .to_string(),
    };
    let list: String = paths.iter().map(|path| format!("- {path}\n")).collect();
    format!(
        "AnkiQuest changes\n=================\n\n\
This repository is AnkiQuest's fork of {up}, licensed\n\
under {spdx} (see {upstream_text}). Upstream's code keeps that licence\n\
and its notices.\n\n\
{licence}\n\n\
Files added by AnkiQuest (source files carry\n\
`SPDX-License-Identifier: {ours}`):\n\n{list}",
        up = fork.upstream,
        spdx = fork.upstream_spdx,
        ours = fork.ours.spdx(),
    )
}

/// The fork's section in `agents/repos/<repo>.md`.
pub fn agents_section(fork: &Fork, languages: &str) -> String {
    let licence = match fork.ours {
        Ours::Agpl => String::new(),
        Ours::Gpl2 => "- **Licence.** Upstream is GPL-2.0 with no \"or later\" statement, so AGPL code can't be combined with it. Our files here are GPL-2.0-or-later, not AGPL; `NOTICE` lists them.\n".into(),
    };
    format!(
        "## This repository\n\n\
{full} is a fork of [{up}](https://github.com/{up}). {purpose}\n\n\
- **Branches.** `master` is our version: upstream plus our CI, Nix shell and Dependabot, AnkiQuest support (the `org.ankiquest` app id and the choice between AnkiDroid and AnkiQuest), and, once published, `org.ankiquest:api`. `ankidroid-provider-check` and `ankiquest-support` are proposals for upstream: keep them in upstream's style, without AnkiQuest-only changes; merge upstream into them when it moves.\n\
- **Upstream merges** come from the sync job's pull request; merge with a merge commit.\n\
- **Languages.** {languages}, as upstream.\n\
{licence}\
- **Releases** are upstream's; don't publish from this fork. The nightly debug APK on `master` is for testing.\n\
- **Checks to run** before pushing: {checks}, and `nix flake check` for Nix changes.\n",
        full = fork.full(),
        up = fork.upstream,
        purpose = fork.purpose,
        checks = BuildParts::checks(&fork.build),
    )
}

/// The commit message for the fork's `ankiquest-ci` branch.
pub fn fork_commit(fork: &Fork) -> String {
    format!(
        "ci: add AnkiQuest CI, Nix, Dependabot and nightly builds\n\n\
Use the shared workflows and dev shell from {ORG}/Infra, as the\n\
other third-party forks do. Nightly debug APKs are published as\n\
AnkiQuest-{app} on every push to master. NOTICE lists our files and\n\
their licence ({ours}).\n\n{ASSISTED_BY}\n",
        app = fork.app,
        ours = fork.ours.spdx(),
    )
}

pub fn fork_pr(fork: &Fork) -> String {
    let files: String = files(fork)
        .iter()
        .map(|(path, _)| format!("| `{path}` | AnkiQuest/Infra template |\n"))
        .collect();
    format!(
        "> [!NOTE]\n> {ASSISTED_BY}\n\n\
Claude Code, writing for hill:\n\n\
Adds the CI, Nix shell, Dependabot and nightly builds every third-party fork has.\n\n\
| File | Source |\n|---|---|\n{files}\n\
Before the first nightly run:\n\n\
- The `COMPANION_RELEASE_KEYSTORE` and `COMPANION_RELEASE_KEY_PASSWORD` organization secrets need access to {full}.\n\
- `FORK_SYNC_TOKEN` needs access to {full} for the sync job.\n\
- Dependabot version updates are off on a new fork: enable them in its settings, under Advanced Security.\n\
{needs}\n\
Tests: not run here; CI runs them.\n",
        full = fork.full(),
        needs = BuildParts::needs(&fork.build),
    )
}

pub fn register_commit(fork: &Fork) -> String {
    format!(
        "feat(agents): add {full}\n\n\
Register the third-party fork of {up}.\n\n\
The sync job merges upstream's {branch}. The agents job writes its\n\
AGENTS.md. shared.md lists it.\n\n{ASSISTED_BY}\n",
        full = fork.full(),
        up = fork.upstream,
        branch = fork.upstream_branch,
    )
}

pub fn register_pr(fork: &Fork) -> String {
    format!(
        "> [!NOTE]\n> {ASSISTED_BY}\n\n\
Claude Code, writing for hill:\n\n\
Registers {full}, a fork of {up}.\n\n\
| File | Change |\n|---|---|\n\
| `sync/forks.json`, `sync/README.md` | The sync job merges upstream `{branch}`. |\n\
| `.github/workflows/agents.yml` | The agents job writes its `AGENTS.md`. |\n\
| `agents/shared.md` | Repository table, fork diagram, third-party list. |\n\
| `agents/repos/{repo}.md` | Its \"This repository\" section. |\n\n\
`FORK_SYNC_TOKEN` needs access to {full} before the jobs run.\n",
        full = fork.full(),
        up = fork.upstream,
        branch = fork.upstream_branch,
        repo = fork.repo,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fork(ours: Ours, build: Build) -> Fork {
        Fork {
            upstream: "someone/Cards".into(),
            upstream_branch: "main".into(),
            upstream_spdx: "MIT".into(),
            repo: "Cards".into(),
            app: "Cards".into(),
            build,
            purpose: "Cards on a watch.".into(),
            ours,
        }
    }

    fn gradle(dir: &str) -> Build {
        Build::Gradle(dir.into())
    }

    fn file(build: Build, name: &str) -> String {
        files(&fork(Ours::Agpl, build))
            .into_iter()
            .find(|(p, _)| p.ends_with(name))
            .unwrap()
            .1
    }

    #[test]
    fn fills_only_our_placeholders() {
        for build in [gradle("android"), Build::Flutter] {
            for (path, text) in files(&fork(Ours::Agpl, build.clone())) {
                let ours = text.replace("${{", "");
                assert!(
                    !ours.contains("{{"),
                    "{path} keeps a placeholder for {build:?}"
                );
            }
        }
        let nightly = file(gradle("android"), "nightly.yml");
        assert!(nightly.contains("${{"), "GitHub expressions stay");
        assert!(nightly.contains("AnkiQuest-Cards"));
    }

    #[test]
    fn dependabot_directory() {
        assert!(file(gradle("android"), "dependabot.yml").contains("directory: /android\n"));
        assert!(file(gradle("."), "dependabot.yml").contains("directory: /\n"));
    }

    #[test]
    fn gradle_build() {
        let ci = file(gradle("android"), "ankiquest-ci.yml");
        assert!(ci.contains("      working-directory: android\n"));
        let nightly = file(gradle("android"), "nightly.yml");
        assert!(
            nightly.contains(
                "      working-directory: android\n      gradle-args: -PabiSplits=true\n"
            )
        );
        assert!(file(gradle("android"), "flake.nix").contains("devShells.${system}.android;"));
        assert!(fork_pr(&fork(Ours::Agpl, gradle("android"))).contains("-PabiSplits=true"));
    }

    #[test]
    fn flutter_build() {
        assert!(file(Build::Flutter, "ankiquest-ci.yml").contains("      build: flutter\n"));
        let nightly = file(Build::Flutter, "nightly.yml");
        assert!(nightly.contains("      build: flutter\n"));
        assert!(!nightly.contains("gradle-args"));
        let dependabot = file(Build::Flutter, "dependabot.yml");
        assert!(dependabot.contains("package-ecosystem: pub\n    directory: /\n"));
        assert!(dependabot.contains("    groups:\n      pub:\n"));
        assert!(file(Build::Flutter, "flake.nix").contains("devShells.${system}.flutter;"));
        assert!(!fork_pr(&fork(Ours::Agpl, Build::Flutter)).contains("abiSplits"));
        let section = agents_section(&fork(Ours::Agpl, Build::Flutter), "Dart");
        assert!(section.contains("`flutter analyze` and `flutter test`"));
    }

    #[test]
    fn agpl_texts() {
        let text = |spdx: &str, name: &str| {
            let mut fork = fork(Ours::Agpl, gradle("."));
            fork.upstream_spdx = spdx.into();
            files(&fork)
                .into_iter()
                .find(|(path, _)| path == name)
                .map(|(_, text)| text)
        };
        assert_eq!(text("MIT", "LICENSE").unwrap(), licence::AGPL_TEXT);
        let notice = text("MIT", "NOTICE").unwrap();
        assert!(notice.contains("under MIT (see LICENSES/MIT.txt)"));
        assert!(notice.contains("(AGPL-3.0-or-later); LICENSE has its text."));
        assert_eq!(text("GPL-3.0", "LICENSE"), None);
        assert_eq!(text("GPL-3.0", AGPL_BESIDE).unwrap(), licence::AGPL_TEXT);
        assert!(text("GPL-3.0", "NOTICE").unwrap().contains("(see LICENSE)"));
        assert_eq!(text("AGPL-3.0", "LICENSE"), None);
        assert_eq!(text("AGPL-3.0", AGPL_BESIDE), None);
    }

    #[test]
    fn gpl2_licence() {
        let all = files(&fork(Ours::Gpl2, gradle(".")));
        assert!(
            all.iter()
                .all(|(_, text)| !text.contains("AGPL-3.0-or-later")
                    || text.starts_with("AnkiQuest changes"))
        );
        let section = agents_section(&fork(Ours::Gpl2, gradle(".")), "Java");
        assert!(section.contains("**Licence.**"));
        assert!(section.starts_with("## This repository\n"));
        assert_eq!(section.matches("\n## ").count(), 0);
    }
}
