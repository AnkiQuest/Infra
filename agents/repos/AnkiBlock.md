## This repository

AnkiQuest/AnkiBlock is a fork of [TrimeraDev/AnkiBlock](https://github.com/TrimeraDev/AnkiBlock): a Flutter app (Dart, with Kotlin for Android) that blocks distracting apps and websites until the day's AnkiDroid or AnkiQuest reviews are done.

- **Branches.** `master` is our version: upstream plus our CI, Nix shell and Dependabot, AnkiQuest support (the `org.ankiquest` app id and the choice between AnkiDroid and AnkiQuest), and, once published, `org.ankiquest:api`. `ankidroid-provider-check` and `ankiquest-support` are proposals for upstream: keep them in upstream's style, without AnkiQuest-only changes; merge upstream into them when it moves.
- **Upstream merges** come from the sync job's pull request; merge with a merge commit.
- **Languages.** Dart, and Kotlin for the Android side, as upstream. The provider code lives on the Kotlin side.
- **Releases** are upstream's; don't publish from this fork. The nightly debug APK on `master` is for testing.
- **Checks to run** before pushing: `flutter analyze && flutter test`, and `nix flake check` for Nix changes.
