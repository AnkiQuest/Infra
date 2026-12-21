## This repository

AnkiQuest/Anki-Android-Backend is a fork of [ankidroid/Anki-Android-Backend](https://github.com/ankidroid/Anki-Android-Backend): the Rust backend and its Kotlin bindings that AnkiQuest-Android depends on.

- **Branches.** `master` is upstream's `main` plus our commits: local build switches, `org.ankiquest` coordinates, the `anki` submodule on AnkiQuest-Anki `master`, and the publishing in `build-release.yml`. Work from `master` and open pull requests against it.
- **Publishing.** `.github/workflows/build-release.yml` builds four ABIs on Ubuntu and checks the AAR. On `master` it publishes `org.ankiquest:ankiquest-backend-android`, `ankiquest-backend-core` and `ankiquest-android-backend-testing` to Maven Central when `VERSION_NAME` is not released yet, then tags it. `VERSION_NAME` is upstream's version plus `-ankiquest.<n>`. Secrets: `MAVEN_CENTRAL_USERNAME`, `MAVEN_CENTRAL_PASSWORD`, `SIGNING_PRIVATE_KEY`, `SIGNING_PASSWORD`.
- **Upstream merges** come from the sync job's pull request; merge with a merge commit. When upstream moves its `anki` submodule, the merge conflicts there: point the submodule at the AnkiQuest-Anki `master` commit that contains upstream's (merge the sync pull request in AnkiQuest-Anki first). Then tag and publish, and bump AnkiQuest-Android. kuma3's backend (Pedrubik2000/kuma3-anki-backend) is merged like an upstream from the sync job's pull request; resolve its conflicts toward kuma3's code (see "Follow the sources' code and history").
- **Upstream's workflows.** Preserve our quick builds on Ubuntu and Windows and the Ubuntu release build when merging upstream. `build-release.yml` also publishes. The published test JAR contains Linux and Windows libraries.
- **No weights.** `build-release.yml` fails if a model file is tracked.
- **Checks to run** before pushing: `./check-rust.sh` for Rust changes. Leave the Android build to `build-release.yml`.
