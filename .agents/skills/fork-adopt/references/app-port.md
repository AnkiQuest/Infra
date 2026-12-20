# Port a third-party app to AnkiQuest

You work in the fork AnkiQuest/<repo>, made by `tools/fork-adopt`. AnkiQuest's Android app is an AnkiDroid fork with application id `org.ankiquest.ankidroid`. It serves AnkiDroid's FlashCardsContract provider under authority `org.ankiquest.ankidroid.flashcards` and permission `org.ankiquest.ankidroid.permission.READ_WRITE_DATABASE`.

Follow the fork's `AGENTS.md` (Conventional Commits, `Assisted-by: Claude Opus 5.5` trailer, PR body opening with the Assisted-by note and "Claude Code, writing for hill:").

The reference is AnkiQuest/garmanki: diff its `master` against sypianski/garmanki, and its `ankiquest-support` and `ankidroid-provider-check` branches too. For apps that use AnkiDroid's `com.ichi2.anki.api` library (it hardcodes AnkiDroid's authority), see how AnkiQuest/AnkiconnectAndroid and AnkiQuest/ankidroid-mcp handle it.

## Pull request `feat: work with AnkiQuest as well as AnkiDroid` (branch `ankiquest-app`, from `master`)

- Rename applicationId, namespace and package to `org.ankiquest.<app>`, so it installs beside upstream's app.
- Port garmanki's `FlashcardApp` list (AnkiDroid and AnkiQuest), its resolver and the signing-key `ProviderCheck`.
- Route every provider call, permission and Intent (reviewer, deck picker) through the chosen app.
- Let the user choose AnkiQuest when both are installed, in upstream's UI style.
- Gradle apps: make the build accept `-PabiSplits=true`: one APK per ABI plus a universal one, as garmanki's build file does. The nightly workflow passes it. Flutter apps need nothing: the shared workflow uses `--split-per-abi`.
- Flutter apps: the provider and Intent calls live in Kotlin under `android/` (a method channel or the plugin upstream uses); port garmanki's resolver and `ProviderCheck` there, and the app choice in Dart.
- Tests like garmanki's `FlashcardAppResolverTest`, `ProviderCheckTest` and `FlashcardAppManifestTest`.
- A README note that this is AnkiQuest's fork, as garmanki's.
- Upstream's language and code style. New files carry the SPDX header NOTICE names, and NOTICE lists them.

## Branches for upstream, pushed without a pull request

- `ankidroid-provider-check`: only the signing-key check for AnkiDroid's provider.
- `ankiquest-support`: upstream's app can also talk to AnkiQuest, without AnkiQuest-only changes such as the rename.

Both use upstream's style and licence and no AnkiQuest SPDX headers.

## Checks

Run `./gradlew testDebugUnitTest lintDebug` in the Gradle folder, or `flutter analyze` and `flutter test` for a Flutter app. Say what didn't run. Watch the first CI run and fix failures your change caused. Leave runs that wait for approval to hill.

## Don't

Push to `master`, merge, touch upstream repositories, approve workflow runs, change settings or secrets, or edit `AGENTS.md`/`CLAUDE.md`.

## Report

PR URL and branches, one line per change, what ran and its result, and decisions for hill (licence, app name, UI wording).
