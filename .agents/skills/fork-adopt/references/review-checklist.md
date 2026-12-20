# fork-adopt review checklist

Mark each item pass or fail. Report only failures, with file and line.

## Fork branch `ankiquest-ci`

- One commit, Conventional Commits subject, body wrapped at 72, ends with `Assisted-by: Claude Opus 5.5`.
- Every added file has an SPDX header matching NOTICE (AGPL-3.0-or-later, or GPL-2.0-or-later when upstream is GPL-2.0 only).
- NOTICE names upstream, upstream's licence and every added file.
- Permissive upstream: `LICENSE` is the AGPL and `LICENSES/<SPDX id>.txt` is upstream's text, unchanged. GPL-3.0 upstream: `LICENSE` is unchanged and `LICENSES/AGPL-3.0-or-later.txt` exists. The README's licence section says the same.
- Gradle app: `working-directory` in both workflows and Dependabot's gradle `directory` point at the folder with `gradlew`. Flutter app: both workflows pass `build: flutter`, Dependabot uses `pub` at `/`, and `flake.nix` uses the `flutter` shell.
- `nightly.yml` names the APK `AnkiQuest-<App>` and the release URL uses the fork's name.
- Upstream workflows that publish or deploy (releases, stores, Pages) have an owner guard; others are untouched.
- No upstream file was changed except where the PR body says why.

## Infra branch `feat/fork-<repo>`

- `sync/forks.json` parses (`jq empty`) and names upstream's real default branch.
- `sync/README.md`, `.github/workflows/agents.yml` and `agents/shared.md` list the fork once, after the previous last third-party fork.
- `agents/shared.md`: table row, diagram line (arrow aligned with the lines around it) and third-party list agree.
- `agents/repos/<repo>.md` starts with `## This repository`, has no other `## ` heading, names the right languages and, for GPL-2.0, the licence item.

## Both pull request bodies

- Start with the `> [!NOTE]` Assisted-by block, then "Claude Code, writing for hill:".
- No emoji, no local paths, hosts, OS or tool limits, no chats with maintainers.
- Only AnkiQuest items are linked with `#N`; upstream items are plain text or full URLs.

## App port (branch `ankiquest-app` and the upstream branches)

- applicationId, namespace and package are `org.ankiquest.<app>`.
- Every provider call, permission and Intent goes through the chosen app; nothing hardcodes `com.ichi2.anki` outside the AnkiDroid entry of the app list.
- The provider's signing key is checked before use.
- Tests cover the resolver, the provider check and the manifest entries.
- `-PabiSplits=true` gives one APK per ABI plus a universal one.
- `ankidroid-provider-check` and `ankiquest-support` hold no AnkiQuest-only changes and use upstream's style and licence.
