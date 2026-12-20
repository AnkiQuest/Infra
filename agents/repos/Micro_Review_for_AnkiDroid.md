## This repository

AnkiQuest/Micro_Review_for_AnkiDroid is a fork of [BenoitMarchand/Micro_Review_for_AnkiDroid](https://github.com/BenoitMarchand/Micro_Review_for_AnkiDroid): an extension app (Kotlin and Java) that reviews AnkiDroid or AnkiQuest cards a few seconds at a time, from a notification, the lock screen or a home screen widget. Upstream is itself the maintained fork of unalkalkan/AnkiDroid-Companion.

- **Branches.** `master` is our version: upstream plus our CI, Nix shell and Dependabot, AnkiQuest support (the `org.ankiquest` app id and the choice between AnkiDroid and AnkiQuest), and, once published, `org.ankiquest:api`. `ankidroid-provider-check` and `ankiquest-support` are proposals for upstream: keep them in upstream's style, without AnkiQuest-only changes; merge upstream into them when it moves.
- **Upstream merges** come from the sync job's pull request; merge with a merge commit.
- **Languages.** Kotlin and Java, as upstream.
- **Releases** are upstream's; don't publish from this fork. The nightly debug APK on `master` is for testing.
- **Checks to run** before pushing: `./gradlew testDebugUnitTest lintDebug`, and `nix flake check` for Nix changes.
