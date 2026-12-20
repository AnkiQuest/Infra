## This repository

AnkiQuest/anki-core-i18n is a fork of [ankitects/anki-core-i18n](https://github.com/ankitects/anki-core-i18n): the strings of Anki's core (Fluent `.ftl` files), AnkiQuest-Anki's `ftl/core-repo` submodule.

- **Branches.** `master` is ankitects/anki-core-i18n `main` plus JSchoreels' strings for FSRS-7 and RWKV, from [JSchoreels/anki-core-i18n](https://github.com/JSchoreels/anki-core-i18n) `fsrs7-i18n`. Work from `master` and open pull requests against it.
- **Upstream merges** come from the sync job's pull request, `sync/ankitects/anki-core-i18n`; JSchoreels' branch from its own, `sync/JSchoreels/anki-core-i18n-fsrs7-i18n`. Merge both with a merge commit. Resolve conflicts toward the source's strings (see "Follow the sources' code and history").
- **Strings only.** No code. A string AnkiQuest-Anki needs goes here first, then AnkiQuest-Anki moves its submodule.
- **After merging,** move AnkiQuest-Anki's `ftl/core-repo` to the new `master` commit in a pull request there.
