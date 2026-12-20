## This repository

AnkiQuest/AnkiDroid-Wear is a fork of [wlky/AnkiDroid-Wear](https://github.com/wlky/AnkiDroid-Wear): a Wear OS app and its phone companion (Java) that review AnkiDroid or AnkiQuest cards on the watch.

- **Branches.** `master` is our version: upstream plus our CI, Nix shell and Dependabot, AnkiQuest support (the `org.ankiquest` app id and the choice between AnkiDroid and AnkiQuest), and, once published, `org.ankiquest:api`. `ankidroid-provider-check` and `ankiquest-support` are proposals for upstream: keep them in upstream's style, without AnkiQuest-only changes; merge upstream into them when it moves.
- **Upstream merges** come from the sync job's pull request; merge with a merge commit.
- **Languages.** Java, as upstream.
- **Licence.** Upstream is GPL-2.0 with no "or later" statement, so AGPL code can't be combined with it. Our files here are GPL-2.0-or-later, not AGPL; `NOTICE` lists them.
- **Releases** are upstream's; don't publish from this fork. The nightly debug APK on `master` is for testing.
- **Checks to run** before pushing: `./gradlew testDebugUnitTest lintDebug`, and `nix flake check` for Nix changes.
