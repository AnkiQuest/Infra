---
name: fork-adopt
description: Adopt a third-party AnkiDroid companion app as an AnkiQuest fork, with the same CI, Nix, Dependabot, nightly builds, sync, AGENTS.md and AnkiQuest support every other third-party fork has. Use when asked to fork, add or adopt a new third-party app into the AnkiQuest org.
---

# Adopt a third-party app

`tools/fork-adopt` does the mechanical work. Run it, review it with a subagent, then port the app. Run commands from an Infra checkout. `<up>` is upstream's `owner/repo`.

## 1. Dry run

```sh
cargo run -q --manifest-path tools/fork-adopt/Cargo.toml -- fork <up> --app <App> --work <scratch dir>
cargo run -q --manifest-path tools/fork-adopt/Cargo.toml -- register <up> --purpose "<one sentence>" --infra <second Infra checkout>
```

- `<App>` names the nightly APK `AnkiQuest-<App>`. Default: upstream's repository name.
- A Flutter app (root `pubspec.yaml` and `android/`) is found without flags and gets the `build: flutter` workflows, Dependabot's `pub` and the `flutter` dev shell. For a Gradle app the tool finds the folder with `gradlew`; pass `--gradle-dir` when it can't.
- `--purpose` is the repository table's sentence, such as "Review AnkiDroid or AnkiQuest cards on Wear OS watches."
- `register` needs a clean checkout of Infra whose `origin` is AnkiQuest/Infra. It branches from `origin/master`, so use a second clone, not the one you work in.
- Without `--apply` nothing changes on GitHub. Both commands prepare a local branch with one commit, write the PR body next to it and print every write they would make.
- A licence the tool can't place (none, unknown, plain `GPL-2.0`) stops it. Ask hill with AskUserQuestion. Options: fork with our files under GPL-2.0-or-later (the AnkiDroid-Wear case), don't fork, or another licence.
- "replaces upstream's <file>" means upstream has a file of that name. Look at the diff. Keep upstream's workflows; guard the ones that publish or deploy with `if: github.repository_owner != 'AnkiQuest'`.

## 2. Review

Start one subagent with `model: "sonnet"` and this prompt, filled in:

> Review two prepared branches against `.agents/skills/fork-adopt/references/review-checklist.md` in <Infra checkout>. Fork clone: <work>/<repo>, branch `ankiquest-ci`, PR body <work>/<repo>-pr.md. Infra clone: <dev>, branch `feat/fork-<repo>`, PR body <dev>/.git/fork-adopt-pr.md. Read only. Report each failed item with file and line, and nothing else.

Fix what it reports. A wrong template or edit is fixed in `tools/fork-adopt` (with a test), not by hand.

## 3. Apply

Rerun both commands with `--apply`. Adopting an app hill asked for counts as hill's go to create the fork and open both pull requests. `fork` is safe to rerun: it skips steps that are done. `register` refuses a fork that is already registered.

## 4. Port the app

Start one subagent (`model: "sonnet"`) with `references/app-port.md` and the fork's name. Review its pull request the same way as in step 2, with the checklist's "App port" items.

## 5. Report

PR links, the licence, and what hill does: give the fork access to the secrets `COMPANION_RELEASE_KEYSTORE` and `COMPANION_RELEASE_KEY_PASSWORD`, add it to the repositories `FORK_SYNC_TOKEN` can write to, enable Dependabot version updates in its settings (off on every new fork), approve the first workflow runs, and review the Infra pull request.
