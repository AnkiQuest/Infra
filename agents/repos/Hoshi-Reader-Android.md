## This repository

AnkiQuest/Hoshi-Reader-Android is a fork of [HuangAntimony/Hoshi-Reader-Android](https://github.com/HuangAntimony/Hoshi-Reader-Android): a Japanese EPUB reader (Kotlin) with Yomitan lookup, audiobook read-along and Anki mining into AnkiDroid or AnkiQuest.

- **Branches.** `master` is our version: upstream plus our CI, Nix shell and Dependabot, AnkiQuest support (the `org.ankiquest` app id and the choice between AnkiDroid and AnkiQuest), and, once published, `org.ankiquest:api`. `ankidroid-provider-check` and `ankiquest-support` are proposals for upstream: keep them in upstream's style, without AnkiQuest-only changes; merge upstream into them when it moves.
- **Upstream merges** come from the sync job's pull request; merge with a merge commit.
- **Languages.** Kotlin, as upstream.
- **Releases** are upstream's; don't publish from this fork. The nightly debug APK on `master` is for testing.
- **Checks to run** before pushing: `./gradlew testDebugUnitTest lintDebug`, and `nix flake check` for Nix changes.
