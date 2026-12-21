<<<<<<< HEAD
# AnkiQuest/Infra

The development environment for the AnkiQuest repositories, on any machine:
one dev shell per kind of repository, a NixOS-on-WSL system (`ankiquest-wsl`),
modules for NixOS and nix-darwin, a winget configuration for Windows and a dev
container.

It also holds AnkiQuest's scheduled jobs and their tools ([sync/](sync/README.md),
`tools/fork-sync`, `tools/source-watch`, `tools/art-pin`) and the source of
every repository's `AGENTS.md` ([agents/](agents/README.md)), and the NixOS
configuration of the host that serves ankiquest.org ([hosting/](hosting/README.md)).

| Shell | Repositories | Main tools |
|---|---|---|
| `server` | AnkiQuest-Server | Rust 1.100.0 (wasm32 and Android targets), cargo-ndk, Node 22, esbuild, wasm-ld, SQLite, Python 3.13, uv, JBR 21, Gradle 9 |
| `desktop` | AnkiQuest-Desktop | Rust 1.100.0, Python 3.12, pyflakes, uv, Node 22 |
| `android` | AnkiQuest-Android, AnkiQuest/ankidroid-mcp, AnkiQuest/AnkiconnectAndroid, AnkiQuest/garmanki (`android/`) | JBR 21, Android SDK (platforms 36, 37.0, 37.1; build tools 35.0.0, 36.0.0, 37.0.0), Node 22 |
| `android-emulator` | the same | `android` plus the emulator and an Android 36 system image |
| `flutter` | AnkiQuest/AnkiBlock | `android` plus Flutter from nixpkgs |
| `android-backend` | AnkiQuest/Anki-Android-Backend | `android` plus NDK r28c and r29, Rust 1.99.0 (Android targets), cargo-ndk, Anki's build tools |
| `anki` | AnkiQuest-Anki | Rust 1.99.0, Node 22, Yarn 4, protoc, uv, n2, ninja, just, rsync |
| `gallery` | AnkiQuest.github.io | Node 22, cwebp |
| `default` | this repository | actionlint, alejandra, gh, jq, nixd, zizmor, Rust |

Every version is in `shells/toolchains.nix`, next to the repository file it
follows. The shells exist for `x86_64-linux`, `aarch64-linux`,
`aarch64-darwin` and `x86_64-darwin` (see [Intel Macs](#intel-macs)).

## Pick a setup

| Machine | Setup | Verify |
|---|---|---|
| Ubuntu, other Linux | [Nix and the shells](#ubuntu-and-other-linux) | `nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| NixOS | [the NixOS module](#nixos) | `direnv version && nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| macOS (Apple silicon, Intel) | [Nix and the shells](#macos), optionally nix-darwin | `nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| Windows, WSL | [NixOS on WSL](#install-nixos-on-wsl) | `wsl -d ankiquest -- nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| Windows, native | [winget](#windows) | `rustup run 1.100.0 rustc --version; node --version; uv python list --only-installed; java -version; & "$env:ANDROID_HOME\cmdline-tools\latest\bin\sdkmanager.bat" --list_installed` |
| Any OS with Docker or Podman | [the dev images](#dev-container) | `docker run --rm ghcr.io/ankiquest/ankiquest-dev-desktop:nightly rustc --version` |

`rustc 1.100.0` from the shell means Nix, the flake and the pinned toolchain
work. Repositories are then cloned and entered as in
[Clone the repositories](#clone-the-repositories) and
[Enter a shell with direnv](#enter-a-shell-with-direnv).

## Binary cache

Every push to `master` puts the shells' closures for `x86_64-linux` in the
Cachix cache `ankiquest`, so entering a shell downloads instead of building.
The NixOS and nix-darwin modules trust it; the flake offers it as
`nixConfig`, which Nix uses for trusted users or with `--accept-flake-config`.
Elsewhere, add it to `/etc/nix/nix.conf`:

```
extra-substituters = https://ankiquest.cachix.org
extra-trusted-public-keys = ankiquest.cachix.org-1:dX/Nw24o2NazxbWxwc2Fmav2YpCkBSMiQIpaNHhH4gY=
```

## Ubuntu and other Linux

Install Nix with flakes, then direnv with nix-direnv:

```sh
sh <(curl -L https://nixos.org/nix/install) --daemon
echo 'experimental-features = nix-command flakes' | sudo tee -a /etc/nix/nix.conf
sudo systemctl restart nix-daemon
nix profile install nixpkgs#direnv nixpkgs#nix-direnv
echo 'source $HOME/.nix-profile/share/nix-direnv/direnvrc' > ~/.config/direnv/direnvrc
echo 'eval "$(direnv hook bash)"' >> ~/.bashrc
```

Binaries Gradle, npm and uv download run as they do on any Linux. The emulator
needs `/dev/kvm` (`sudo usermod -aG kvm $USER`).

## macOS

On Apple silicon and Intel Macs, install Nix the same way (`sh <(curl -L
https://nixos.org/nix/install)`), add the `experimental-features` line to
`/etc/nix/nix.conf`, and install direnv and nix-direnv as above (`zsh` users
hook `direnv hook zsh` into `~/.zshrc`).

With nix-darwin, import the module instead of installing direnv by hand:

```nix
# flake.nix of your nix-darwin configuration
inputs.ankiquest-dev.url = "github:AnkiQuest/Infra";
# in darwinSystem's modules:
inputs.ankiquest-dev.darwinModules.ankiquest-dev
```

It enables flakes, direnv with nix-direnv, git with LFS and gh. Set
`ankiquest.dev.direnv = "user";` when home-manager already sets up direnv. On
macOS Gradle uses AGP's own aapt2; the JBR comes from JetBrains as on Linux.

### Intel Macs

nixpkgs 26.11 dropped `x86_64-darwin`, so Intel Macs take every package from
the `nixpkgs-x86_64-darwin` input, NixOS 26.05, the last release that builds
it (supported until the end of 2026). The pins in `shells/toolchains.nix` hold
there: Rust 1.100.0 and 1.99.0, platforms 36 and 37.0, build tools 35.0.0 to
37.0.0, NDK r28c and r29, Node 22.23.5, Python 3.12 and 3.13. Gaps:

- No pinned JBR. JetBrains' `osx-x64` build has no hash in
  `shells/toolchains.nix` yet; the shells use nixpkgs' JDK 21 (Zulu) as
  `JAVA_HOME` and let Gradle download the JBR its daemon asks for.
  `packages.x86_64-darwin.jbr` is that JDK. To pin it, add an `x86_64-darwin`
  entry with `arch = "osx-x64"` and the hash `nix build .#jbr` reports.
- Other tools (gh, uv, esbuild, Gradle) are 26.05's versions, not the
  unstable ones the other systems get.
- No SDK platform 37.1: 26.05's `androidenv` stops at 37.0, so
  AnkiQuest-Android (`compileSdk` 37.1) does not build in the Intel Mac
  shell.
- When 26.05 goes out of support, `x86_64-darwin` and the input are removed;
  Intel Macs then use the dev container.

## NixOS

Import the module in your system flake:

```nix
inputs.ankiquest-dev = {
  url = "github:AnkiQuest/Infra";
  inputs.nixpkgs.follows = "nixpkgs";
};
# in nixosSystem's modules:
inputs.ankiquest-dev.nixosModules.ankiquest-dev
{ankiquest.dev.shells = ["server" "android"];}
```

It enables flakes, direnv with nix-direnv, nix-ld with the libraries the
downloaded binaries need, git with LFS, gh and a few command-line tools.
`ankiquest.dev.shells` keeps those shells built (see
[Keep only some shells](#keep-only-some-shells)), and
`ankiquest.dev.direnv = "user"` leaves direnv to home-manager. `ankiquest-wsl`
is this module plus NixOS-WSL.

## Windows

Native Windows uses no Nix: `windows/configuration.dsc.yaml` installs Git,
rustup with the pinned toolchains and targets, Node, uv with the pinned Python
versions, a JDK 21 for Gradle, the Android command-line tools and the SDK
packages the shells carry. The versions are generated from
`shells/toolchains.nix`. Download it from the
[nightly release](https://github.com/AnkiQuest/Infra/releases/tag/nightly)
or use the one in a checkout. In an elevated PowerShell:

```powershell
winget configure --file windows\configuration.dsc.yaml --accept-configuration-agreements
```

Open a new terminal afterwards, so `ANDROID_HOME` and the new `PATH` apply.
Gradle downloads the JetBrains runtime its daemon asks for. Anki's own build
(`./ninja`) and AnkiQuest/Anki-Android-Backend's are not set up here; use WSL for
those.

## Dev container

The nightly workflow publishes one image per shell, built with Nix:
`ghcr.io/ankiquest/ankiquest-dev-{server,desktop,android,anki}`, tagged
`nightly` and with each commit of `master`. Each holds the shell's environment,
a user `dev` and `/work`:

```sh
docker run -it -v "$PWD:/work" ghcr.io/ankiquest/ankiquest-dev-android:nightly
```

`.devcontainer/<shell>/devcontainer.json` opens a checkout in one of them, for
VS Code, JetBrains Gateway, `devcontainer up` or anything else that reads
`devcontainer.json`, on Docker or Podman; copy it into another repository's
`.devcontainer/` to use it there. Binaries Gradle, npm and uv download run
through nix-ld, as on NixOS.

The alternative is `.devcontainer/nix/`: an Ubuntu image with Nix and direnv
from this flake, which builds the shells itself. Open this repository in it;
clone the other repositories under `/workspaces` and enter them with `.envrc`
as below. Use it for `android-backend` and `android-emulator`, which have no
image, or to try local changes to the shells. The emulator does not run in a
container.

## Install NixOS on WSL

On Windows, in PowerShell:

```powershell
wsl --install --no-distribution
wsl --update
```

Then download `ankiquest-wsl.wsl` from the
[nightly release](https://github.com/AnkiQuest/Infra/releases/tag/nightly),
built from every commit to `master`, check it against `SHA256SUMS`, and import
it:

```powershell
wsl --install --from-file ankiquest-wsl.wsl --name ankiquest
wsl -d ankiquest
```

The user is `hill`. The image is `ankiquest-wsl-release`: `ankiquest-wsl`
without kept dev shells, to stay under GitHub's 2 GiB asset limit. Each shell
is fetched on its first `nix develop`; to keep all of them built, as
`ankiquest.dev.shells` lists (see below), switch once:

```sh
sudo nixos-rebuild switch --flake github:AnkiQuest/Infra#ankiquest-wsl
```

Or build the image yourself on any Linux machine with Nix:

```sh
nix build .#nixosConfigurations.ankiquest-wsl-release.config.system.build.tarballBuilder
sudo ./result/bin/nixos-wsl-tarball-builder ankiquest-wsl.wsl
# install it as above
```

Use `ankiquest-wsl` instead of `ankiquest-wsl-release` for an image with every
shell in `ankiquest.dev.shells` built in; it is several GB and needs the
Android SDK and JetBrains downloads.

### Memory and swap

Gradle (AnkiDroid asks for a 3 GB heap, plus Kotlin and test workers) and the
Anki build need more memory than WSL gives by default. WSL sets memory and swap
from Windows, not from NixOS, in `%USERPROFILE%\.wslconfig`:

```ini
[wsl2]
memory=16GB
swap=16GB
processors=8

[experimental]
autoMemoryReclaim=gradual
sparseVhd=true
```

Run `wsl --shutdown` after changing it. With 16 GB of RAM or less on the
machine, give WSL half and keep the swap; if Gradle still runs out, add
`org.gradle.workers.max=4` to `~/.gradle/gradle.properties`.

`/tmp` is on the WSL disk, not in memory, and is emptied at boot.

## Clone the repositories

```sh
mkdir -p ~/src && cd ~/src
for repo in AnkiQuest-Server AnkiQuest-Desktop AnkiQuest-Android Anki-Android-Backend AnkiQuest-Anki \
    ankidroid-mcp AnkiconnectAndroid garmanki \
    AnkiQuest.github.io Infra; do gh repo clone "AnkiQuest/$repo"; done
git -C Anki-Android-Backend submodule update --init
git -C AnkiQuest.github.io submodule update --init
```

Sign in first with `gh auth login`.

## Enter a shell with direnv

Every repository's `flake.nix` takes its shell from here, so one line in an
`.envrc` in each checkout does it; run `direnv allow` there:

```sh
echo "use flake" > .envrc
```

| Repository | Shell its flake takes |
|---|---|
| AnkiQuest-Server | `server` |
| AnkiQuest-Desktop | `desktop` |
| AnkiQuest-Android, AnkiQuest/ankidroid-mcp, AnkiQuest/AnkiconnectAndroid, AnkiQuest/garmanki | `android` |
| AnkiQuest/Anki-Android-Backend | `android-backend` |
| AnkiQuest-Anki | `anki` |
| AnkiQuest.github.io | `gallery` |
| AnkiQuest/Infra | `default` |

To try local changes to this repository, use `path:` instead:
`use flake path:$HOME/src/Dev#android`. `.envrc` is not ignored in
every repository; add it to `.git/info/exclude` instead of committing it.

Without direnv: `nix develop github:AnkiQuest/Infra#android`.

### Notes per repository

- **AnkiQuest-Server.** `crates/rules` builds Android libraries with NDK r28c,
  which only the `android-backend` shell carries. In the `server` shell:
  `export ANDROID_NDK_HOME=$(nix build --no-link --print-out-paths github:AnkiQuest/Infra#android-sdk-ndk)/libexec/android-sdk/ndk/28.2.13676358`.
  The binding tests on Python 3.9: `uv run --python 3.9 ...`. CI runs the
  Kotlin bindings with Gradle 9.8.0; nixpkgs has 9.9.
- **AnkiQuest-Desktop.** The add-on tests that load Anki need `aqt` in a venv:
  `uv venv --python 3.12 && uv pip install -r tests/requirements-anki-26.9.4.txt`
  (or `--python 3.9` with `requirements-anki-24.11.txt`, the oldest Anki the
  add-on supports), then
  `.venv/bin/python -m unittest discover -s tests`. uv's CPython and the PyQt6
  wheels run through nix-ld.
- **AnkiQuest/Anki-Android-Backend.** Its build runs `rustup target add` and
  `cargo install cargo-ndk@4.1.2`. The shell's `rustup` only accepts targets
  the pinned toolchain has; cargo-ndk 4.1.2 is on the path, and `cargo install`
  builds it once more into `~/.cargo/bin`. `ANDROID_NDK_HOME` is NDK r29.
- **anki.** `NODE_BINARY`, `YARN_BINARY`, `PROTOC_BINARY` and `UV_BINARY`
  point at Nix's tools, so `./ninja` downloads none of them. uv still installs
  the CPython `.python-version` names.

## Manual steps

These never go into this or any other repository:

- **Garmin Connect IQ SDK** (AnkiQuest/garmanki `watch/`). Proprietary and not in
  nixpkgs. Download the SDK manager from
  https://developer.garmin.com/connect-iq/sdk/, install SDK 9.x to
  `~/connectiq-sdk`, and add its `bin` to `PATH` as AnkiQuest/garmanki's
  `CLAUDE.md` says. Its binaries run through nix-ld; the simulator needs WSLg.
  `watch/developer_key` is yours to generate and keep.
- **Signing keys and service files**: release keystores,
  `keystore.properties`, `google-services.json`, Play and Maven Central
  credentials. Copy them in from your password manager.
- **`gh auth login`** and your git identity.

## Keep only some shells

`ankiquest.dev.shells` in `nixos/hosts/ankiquest-wsl/configuration.nix` lists
the shells the system keeps built: `nixos-rebuild` fetches them, garbage
collection keeps them and they open offline. Any other shell is fetched when
first entered. A weekly collection removes anything older than 14 days that no
system generation or direnv checkout uses.

## Update the pins

- **nixpkgs, NixOS-WSL, rust-overlay**: `nix flake update <input>`, then
  `nix flake check` and commit `flake.lock`. rust-overlay has to be new enough
  to know a Rust version before `shells/toolchains.nix` can name it.
- **Rust, Android SDK, NDK, JBR, Node, Python**: change the value in
  `shells/toolchains.nix` when the file named in its comment changes, then
  regenerate the Windows configuration:
  `cp $(nix build --no-link --print-out-paths .#windows-configuration) windows/configuration.dsc.yaml`
  (`checks.windows-configuration` fails until they match). For a new JBR build, set
  `jbrBuild`, put `lib.fakeHash` in the hashes, and copy the hashes `nix build
  .#jbr` reports (do this on x86_64 and arm64, or with
  `nix store prefetch-file`).
- **Node, Python, Gradle, protoc and the rest** come from nixpkgs and move with
  `nix flake update nixpkgs`.

Then `nix flake check --all-systems`, `nix fmt`, and enter each shell you
touched.

## Other flakes

The other AnkiQuest repositories take their shells and formatter from here
instead of pinning their own:

```nix
inputs.ankiquest-dev = {
  url = "github:AnkiQuest/Infra";
  inputs.nixpkgs.follows = "nixpkgs";
};
# outputs:
devShells = ankiquest-dev.devShells;            # or pick one: .${system}.android
formatter = ankiquest-dev.formatter;
checks.${system}.formatting = ankiquest-dev.lib.formatCheck pkgs ./.;
```

A flake that loops over `ankiquest-dev.lib.systems` takes `pkgs` from
`ankiquest-dev.legacyPackages.${system}`, not from its own nixpkgs, which
cannot evaluate `x86_64-darwin`.

`overlays.default` adds the pinned toolchains as `pkgs.ankiquest` (`jbr`,
`rust.current`, `rust.anki`, `androidSdk.{app,emulator,backend}`), and
`lib.versions` holds the pins as plain values.

## Licence

AGPL-3.0-or-later ([LICENSE](LICENSE)).

## Shared workflows

Workflows more than one repository runs are reusable workflows in
`.github/workflows/`, called with
`uses: AnkiQuest/Infra/.github/workflows/<name>.yml@master`:

| Workflow | Does | Inputs |
|---|---|---|
| `android-ci.yml` | Gradle build, lint and unit tests with Temurin 17; `nix flake check` and a debug build in the repository's dev shell | `working-directory`, `jobs` (`gradle nix`, or one of them), `submodules`, `shell` (`runner`, or `nix` to run Gradle in the repository's dev shell), `skip` |
| `android-release.yml` | One APK per ABI (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`) and a universal one, from Gradle ABI splits, published as the `nightly` pre-release or the pushed tag's release as `<name>-<version>-<abi>.apk` and `<name>-<version>-universal.apk` with `SHA256SUMS.txt`; self-updating apps pick the first of `Build.SUPPORTED_ABIS` with an asset, else universal | `name`, `version` (empty leaves it out of the names), `release` (`nightly`, `tag`, `none`), `working-directory`, `gradle-task`, `gradle-args`, `apk-dir`, `local-properties`, `java-distribution`, `java-version`, `submodules`, `shell` (`runner`, or `nix` for the repository's dev shell), `abis`, `build-type` (`debug` or `release`; release needs `apksigner`), `signing` (`debug` with secret `DEBUG_KEYSTORE`, or `apksigner` with secrets `SIGNING_KEYSTORE`, `SIGNING_KEY_PASSWORD`, `key-alias` and `cert-subject`), `expected-version-code`, `aliases`, `manifest`, `manifest-fields`, `title`, `notes`, `notes-file`, `timeout-minutes`; the caller grants `contents: write` |
| `banner.yml` | Draws the README banner and social preview with `ankiquest-banner` and fails unless the committed images have the same pixels; uploads the drawings as the `banner` artifact | `screens-artifact` and `screens-path` (screens not committed), `on-stale` (`fail` or `report`; output `stale`) |
| `nix-check.yml` | `nix flake check`, the formatter's check, actionlint, zizmor and the caller's commands in its dev shell | `flake` (`.`, or `github:AnkiQuest/Infra` without a flake), `flake-check`, `all-systems`, `format` (paths, empty skips), `actionlint`, `zizmor` (rules in the caller's `.github/zizmor.yml`), `run`, `rust-cache`, `image` (`nixos/nix` on GitHub's runners), `free-disk-space`, `timeout-minutes`, `skip` |
| `labels.yml`, `pr-labels.yml`, `issue-labels.yml` | Shared label set, review status, newcomers, area labels from `.github/labeler.yml`, and issue triage | Copy `ankiquest-labels.yml` and `pr-scan.yml`. The trusted caller grants `issues: write` for issue labels and `pull-requests: write` for PR labels. |

Tools two or more repositories use are Rust, in `tools/`. Callers install
them with cargo, in CI and locally. CI does it in `runner.temp`, so the
caller's `rust-toolchain.toml` and `.cargo/config.toml` don't apply, and
without a cache, so no other run can supply the binary:

```yaml
- name: Install ankiquest-ci
  working-directory: ${{ runner.temp }}
  run: cargo install --locked --debug --git https://github.com/AnkiQuest/Infra --branch master --root . ankiquest-ci
- run: '"$RUNNER_TEMP/bin/ankiquest-ci" art --out art masters.zip manifest.json'
```

`ankiquest-ci` has the CI checks and downloads repositories share. A
repository's `.github/ankiquest-ci.yml` says what `server-data` and
`workflows` need to know; `tools/ci/src/config.rs` documents it.

| Command | Does |
|---|---|
| `art` | Downloads the pinned Art assets it is given from the repository the pin names, checks their SHA-256 and unpacks the zips |
| `server-data` | Copies AnkiQuest-Server `master`'s fixtures and API examples into the repository's test folders |
| `art-guard` | Fails on committed companion pictures |
| `screenshot-baseline` | Waits for the screenshot baseline of the exact base commit |
| `workflows` | Required checks run in the merge queue, unfiltered; only pull request runs cancel each other |

Every AnkiQuest repository takes these workflows and actions at `master`,
so a change here runs everywhere at once. They are kept to these rules:

- Third-party actions, `actions/*` included, are pinned to a full commit
  SHA with the release in a comment; Dependabot (`.github/dependabot.yml`)
  proposes new SHAs weekly, a week after each release.
- Workflows start with read-only permissions or `permissions: {}`. Each job
  declares the permissions it needs.
- `run:` steps take inputs, event fields and secrets through `env:`.
  Checkouts set `persist-credentials: false`. Label jobs use trusted
  default-branch code.
- CI runs zizmor (`zizmor / check`) next to actionlint, with the rules in
  `.github/zizmor.yml`.
- `.github/CODEOWNERS` asks hill or Aldana to review every change to
  `.github/` and `shells/`.

Copy `.github/workflows/pr-scan.yml` alongside the repository's Labels workflow. The read-only job named `scan` checks GitHub's mergeability result for the pull request under review. It also reports on merge groups after GitHub has formed them. GitHub can withhold normal pull request events on conflicting branches. A push to `master` and the scheduled conflict sweep refresh the “Has Conflicts” label for open pull requests.

When **Pull request scan** finishes, the default branch's Labels workflow asks GitHub which pull request produced the run. It reads the latest state, updates conflict, review and newcomer labels, and applies the repository's area rules to changed paths. Forked pull requests use the same flow. The write job loads only Infra's `master` and GitHub's metadata. A scheduled or manual Labels run also reconciles open pull requests and clears stale review and conflict labels after missed closes.

“Needs Review” marks an open pull request waiting on a reviewer. Drafts, an approval by another member, or a member's change request on its current head clear the label. The rule lives in `.github/scripts/needs-review.ts`.

The label jobs have no concurrency group, since GitHub cancels queued runs of a group and leaves the cancelled run on the head commit as a failed check. Overlapping runs are safe: each reads the current state from the API, makes its label calls through `.github/scripts/labels.ts` (idempotent; a 404 or 422 from a label already changed is no error) and reads again after a change. A request GitHub keeps failing after the retries is a warning; the next run or the sweep corrects it.

A change that touches only documentation skips the checks that cost time.
The action `.github/actions/code-changed` outputs `code`:
`'false'` only when every file the pull request, merge queue entry or push
changed matches a docs glob (input `docs`, default `**/*.md`, `LICENSE*`,
`LICENSES/**`, `docs/**`, `.github/ISSUE_TEMPLATE/**`,
`.github/pull_request_template.md`; more in `extra-docs`). Other events, a
new branch, a force push and a diff the API can't list are `'true'`. It reads
the diff from the GitHub API, so the job needs no checkout:

```yaml
jobs:
  changes:
    runs-on: ubuntu-latest
    outputs:
      code: ${{ steps.changed.outputs.code }}
    steps:
      - id: changed
        uses: AnkiQuest/Infra/.github/actions/code-changed@master
  build:
    needs: changes
    if: needs.changes.outputs.code == 'true'
```

A job skipped by `if` counts as passing a required check, but a skipped
matrix job or a skipped job calling a reusable workflow reports under
another name. Keep such a job and skip its steps instead: `nix-check.yml` and
`android-ci.yml` take `skip: ${{ needs.changes.outputs.code != 'true' }}`.

A rolling pre-release such as `nightly` is published with the action
`.github/actions/nightly-release` (inputs `title`, `files`, one path or glob
per line, `notes` or `notes-file`, `tag`, default `nightly`). It updates the
release in place instead of deleting and recreating it: it moves the tag to
the commit, sets title and notes, uploads the files with `--clobber` and
deletes assets that are no longer built, retrying each API call with
backoff. GitHub drafts a release in the background when its tag is deleted,
so the action publishes only once that has happened and checks that the
release ends published. The job needs `contents: write`. `android-release.yml` and
`nightly.yml` use it, as do AnkiQuest-Desktop's and AnkiQuest-Android's
nightlies.

```yaml
- uses: AnkiQuest/Infra/.github/actions/nightly-release@master
  with:
    title: AnkiQuest nightly
    notes: Built from ${{ github.sha }}.
    files: |
      AnkiQuest.apk
      nightly.json
```

APKs are signed with the action `.github/actions/sign-apks` (inputs `files`,
one path or glob per line, `keystore`, `password`, `key-alias`,
`certificate`). It checks that each APK carries that certificate alone and
writes no `.idsig` files. `android-release.yml` and AnkiQuest-Android's
`ankiquest_apk.yml` use it.

`tests/labels.test.ts` tests the label set and the scripts,
`tests/code-changed.test.ts` the action's glob rules,
`tests/nightly-release.test.ts` the nightly release against a fake `gh` and
`tests/sign-apks.test.ts` the signing against a fake `apksigner`:
`nix develop .#gallery -c node --experimental-strip-types --test tests/*.test.ts`.

## README banner and social preview

Every repository with a README banner draws it, and its social preview,
with one tool: `ankiquest-banner` (`tools/banner`, also
`nix run github:AnkiQuest/Infra#banner`). The repository keeps
only its inputs in `docs/graphics/banner.toml`: title and tagline, the
companion pose (a master of the pinned AnkiQuest-Art release), its screens
with their frames (`window`, `browser` or `phone`) and the command that
records them. Both images are 1280x741 and 1280x640 pixels, in the same
gradient, light, Roboto and layout everywhere.

```sh
# From the repository root: redraw both images.
cargo install --locked --git https://github.com/AnkiQuest/Infra ankiquest-ci ankiquest-banner
ankiquest-ci art --out art masters.zip manifest.json
ankiquest-banner --server .
# Record the screens first, with the configuration's record command.
ankiquest-banner --server . --record
# Compare with the committed images, as CI does; write the drawings to a folder.
ankiquest-banner --server . --check --out /tmp/banner
```

`--check` exits 1 when a committed image differs from the drawing in any
pixel, or the social preview is 1,000,000 bytes or more (GitHub's limit),
and 2 when an input cannot be read. `banner.yml` runs it in CI. A change
to the tool that changes pixels changes every caller's images: redraw them
in each repository.
=======
# AnkiQuest/Infra

The development environment for the AnkiQuest repositories, on any machine:
one dev shell per kind of repository, a NixOS-on-WSL system (`ankiquest-wsl`),
modules for NixOS and nix-darwin, a winget configuration for Windows and a dev
container.

It also holds AnkiQuest's scheduled jobs and their tools ([sync/](sync/README.md),
`tools/fork-sync`, `tools/source-watch`, `tools/art-pin`) and the source of
every repository's `AGENTS.md` ([agents/](agents/README.md)), and the NixOS
configuration and cloud setup of the host that serves ankiquest.org ([hosting/](hosting/README.md)).

| Shell | Repositories | Main tools |
|---|---|---|
| `server` | AnkiQuest-Server | Rust 1.100.0 (wasm32 and Android targets), cargo-ndk, Node 22, esbuild, wasm-ld, SQLite, Python 3.13, uv, JBR 21, Gradle 9 |
| `desktop` | AnkiQuest-Desktop | Rust 1.100.0, Python 3.12, pyflakes, uv, Node 22 |
| `android` | AnkiQuest-Android, AnkiQuest/ankidroid-mcp, AnkiQuest/AnkiconnectAndroid, AnkiQuest/garmanki (`android/`) | JBR 21, Android SDK (platforms 36, 37.0, 37.1; build tools 35.0.0, 36.0.0, 37.0.0), Node 22 |
| `android-emulator` | the same | `android` plus the emulator and an Android 36 system image |
| `flutter` | AnkiQuest/AnkiBlock | `android` plus Flutter from nixpkgs |
| `android-backend` | AnkiQuest/Anki-Android-Backend | `android` plus NDK r28c and r29, Rust 1.99.0 (Android targets), cargo-ndk, Anki's build tools |
| `anki` | AnkiQuest-Anki | Rust 1.99.0, Node 22, Yarn 4, protoc, uv, n2, ninja, just, rsync |
| `gallery` | AnkiQuest.github.io | Node 22, cwebp |
| `default` | this repository | actionlint, alejandra, gh, jq, nixd, zizmor, Rust |

Every version is in `shells/toolchains.nix`, next to the repository file it
follows. The shells exist for `x86_64-linux`, `aarch64-linux`,
`aarch64-darwin` and `x86_64-darwin` (see [Intel Macs](#intel-macs)).

## Pick a setup

| Machine | Setup | Verify |
|---|---|---|
| Ubuntu, other Linux | [Nix and the shells](#ubuntu-and-other-linux) | `nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| NixOS | [the NixOS module](#nixos) | `direnv version && nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| macOS (Apple silicon, Intel) | [Nix and the shells](#macos), optionally nix-darwin | `nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| Windows, WSL | [NixOS on WSL](#install-nixos-on-wsl) | `wsl -d ankiquest -- nix develop github:AnkiQuest/Infra#desktop --command rustc --version` |
| Windows, native | [winget](#windows) | `rustup run 1.100.0 rustc --version; node --version; uv python list --only-installed; java -version; & "$env:ANDROID_HOME\cmdline-tools\latest\bin\sdkmanager.bat" --list_installed` |
| Any OS with Docker or Podman | [the dev images](#dev-container) | `docker run --rm ghcr.io/ankiquest/ankiquest-dev-desktop:nightly rustc --version` |

`rustc 1.100.0` from the shell means Nix, the flake and the pinned toolchain
work. Repositories are then cloned and entered as in
[Clone the repositories](#clone-the-repositories) and
[Enter a shell with direnv](#enter-a-shell-with-direnv).

## Binary cache

Every push to `master` puts the shells' closures for `x86_64-linux` in the
Cachix cache `ankiquest`, so entering a shell downloads instead of building.
The NixOS and nix-darwin modules trust it; the flake offers it as
`nixConfig`, which Nix uses for trusted users or with `--accept-flake-config`.
Elsewhere, add it to `/etc/nix/nix.conf`:

```
extra-substituters = https://ankiquest.cachix.org
extra-trusted-public-keys = ankiquest.cachix.org-1:dX/Nw24o2NazxbWxwc2Fmav2YpCkBSMiQIpaNHhH4gY=
```

## Ubuntu and other Linux

Install Nix with flakes, then direnv with nix-direnv:

```sh
sh <(curl -L https://nixos.org/nix/install) --daemon
echo 'experimental-features = nix-command flakes' | sudo tee -a /etc/nix/nix.conf
sudo systemctl restart nix-daemon
nix profile install nixpkgs#direnv nixpkgs#nix-direnv
echo 'source $HOME/.nix-profile/share/nix-direnv/direnvrc' > ~/.config/direnv/direnvrc
echo 'eval "$(direnv hook bash)"' >> ~/.bashrc
```

Binaries Gradle, npm and uv download run as they do on any Linux. The emulator
needs `/dev/kvm` (`sudo usermod -aG kvm $USER`).

## macOS

On Apple silicon and Intel Macs, install Nix the same way (`sh <(curl -L
https://nixos.org/nix/install)`), add the `experimental-features` line to
`/etc/nix/nix.conf`, and install direnv and nix-direnv as above (`zsh` users
hook `direnv hook zsh` into `~/.zshrc`).

With nix-darwin, import the module instead of installing direnv by hand:

```nix
# flake.nix of your nix-darwin configuration
inputs.ankiquest-dev.url = "github:AnkiQuest/Infra";
# in darwinSystem's modules:
inputs.ankiquest-dev.darwinModules.ankiquest-dev
```

It enables flakes, direnv with nix-direnv, git with LFS and gh. Set
`ankiquest.dev.direnv = "user";` when home-manager already sets up direnv. On
macOS Gradle uses AGP's own aapt2; the JBR comes from JetBrains as on Linux.

### Intel Macs

nixpkgs 26.11 dropped `x86_64-darwin`, so Intel Macs take every package from
the `nixpkgs-x86_64-darwin` input, NixOS 26.05, the last release that builds
it (supported until the end of 2026). The pins in `shells/toolchains.nix` hold
there: Rust 1.100.0 and 1.99.0, platforms 36 and 37.0, build tools 35.0.0 to
37.0.0, NDK r28c and r29, Node 22.23.5, Python 3.12 and 3.13. Gaps:

- No pinned JBR. JetBrains' `osx-x64` build has no hash in
  `shells/toolchains.nix` yet; the shells use nixpkgs' JDK 21 (Zulu) as
  `JAVA_HOME` and let Gradle download the JBR its daemon asks for.
  `packages.x86_64-darwin.jbr` is that JDK. To pin it, add an `x86_64-darwin`
  entry with `arch = "osx-x64"` and the hash `nix build .#jbr` reports.
- Other tools (gh, uv, esbuild, Gradle) are 26.05's versions, not the
  unstable ones the other systems get.
- No SDK platform 37.1: 26.05's `androidenv` stops at 37.0, so
  AnkiQuest-Android (`compileSdk` 37.1) does not build in the Intel Mac
  shell.
- When 26.05 goes out of support, `x86_64-darwin` and the input are removed;
  Intel Macs then use the dev container.

## NixOS

Import the module in your system flake:

```nix
inputs.ankiquest-dev = {
  url = "github:AnkiQuest/Infra";
  inputs.nixpkgs.follows = "nixpkgs";
};
# in nixosSystem's modules:
inputs.ankiquest-dev.nixosModules.ankiquest-dev
{ankiquest.dev.shells = ["server" "android"];}
```

It enables flakes, direnv with nix-direnv, nix-ld with the libraries the
downloaded binaries need, git with LFS, gh and a few command-line tools.
`ankiquest.dev.shells` keeps those shells built (see
[Keep only some shells](#keep-only-some-shells)), and
`ankiquest.dev.direnv = "user"` leaves direnv to home-manager. `ankiquest-wsl`
is this module plus NixOS-WSL.

## Windows

Native Windows uses no Nix: `windows/configuration.dsc.yaml` installs Git,
rustup with the pinned toolchains and targets, Node, uv with the pinned Python
versions, a JDK 21 for Gradle, the Android command-line tools and the SDK
packages the shells carry. The versions are generated from
`shells/toolchains.nix`. Download it from the
[nightly release](https://github.com/AnkiQuest/Infra/releases/tag/nightly)
or use the one in a checkout. In an elevated PowerShell:

```powershell
winget configure --file windows\configuration.dsc.yaml --accept-configuration-agreements
```

Open a new terminal afterwards, so `ANDROID_HOME` and the new `PATH` apply.
Gradle downloads the JetBrains runtime its daemon asks for. Anki's own build
(`./ninja`) and AnkiQuest/Anki-Android-Backend's are not set up here; use WSL for
those.

## Dev container

The nightly workflow publishes one image per shell, built with Nix:
`ghcr.io/ankiquest/ankiquest-dev-{server,desktop,android,anki}`, tagged
`nightly` and with each commit of `master`. Each holds the shell's environment,
a user `dev` and `/work`:

```sh
docker run -it -v "$PWD:/work" ghcr.io/ankiquest/ankiquest-dev-android:nightly
```

`.devcontainer/<shell>/devcontainer.json` opens a checkout in one of them, for
VS Code, JetBrains Gateway, `devcontainer up` or anything else that reads
`devcontainer.json`, on Docker or Podman; copy it into another repository's
`.devcontainer/` to use it there. Binaries Gradle, npm and uv download run
through nix-ld, as on NixOS.

The alternative is `.devcontainer/nix/`: an Ubuntu image with Nix and direnv
from this flake, which builds the shells itself. Open this repository in it;
clone the other repositories under `/workspaces` and enter them with `.envrc`
as below. Use it for `android-backend` and `android-emulator`, which have no
image, or to try local changes to the shells. The emulator does not run in a
container.

## Install NixOS on WSL

On Windows, in PowerShell:

```powershell
wsl --install --no-distribution
wsl --update
```

Then download `ankiquest-wsl.wsl` from the
[nightly release](https://github.com/AnkiQuest/Infra/releases/tag/nightly),
built from every commit to `master`, check it against `SHA256SUMS`, and import
it:

```powershell
wsl --install --from-file ankiquest-wsl.wsl --name ankiquest
wsl -d ankiquest
```

The user is `hill`. The image is `ankiquest-wsl-release`: `ankiquest-wsl`
without kept dev shells, to stay under GitHub's 2 GiB asset limit. Each shell
is fetched on its first `nix develop`; to keep all of them built, as
`ankiquest.dev.shells` lists (see below), switch once:

```sh
sudo nixos-rebuild switch --flake github:AnkiQuest/Infra#ankiquest-wsl
```

Or build the image yourself on any Linux machine with Nix:

```sh
nix build .#nixosConfigurations.ankiquest-wsl-release.config.system.build.tarballBuilder
sudo ./result/bin/nixos-wsl-tarball-builder ankiquest-wsl.wsl
# install it as above
```

Use `ankiquest-wsl` instead of `ankiquest-wsl-release` for an image with every
shell in `ankiquest.dev.shells` built in; it is several GB and needs the
Android SDK and JetBrains downloads.

### Memory and swap

Gradle (AnkiDroid asks for a 3 GB heap, plus Kotlin and test workers) and the
Anki build need more memory than WSL gives by default. WSL sets memory and swap
from Windows, not from NixOS, in `%USERPROFILE%\.wslconfig`:

```ini
[wsl2]
memory=16GB
swap=16GB
processors=8

[experimental]
autoMemoryReclaim=gradual
sparseVhd=true
```

Run `wsl --shutdown` after changing it. With 16 GB of RAM or less on the
machine, give WSL half and keep the swap; if Gradle still runs out, add
`org.gradle.workers.max=4` to `~/.gradle/gradle.properties`.

`/tmp` is on the WSL disk, not in memory, and is emptied at boot.

## Clone the repositories

```sh
mkdir -p ~/src && cd ~/src
for repo in AnkiQuest-Server AnkiQuest-Desktop AnkiQuest-Android Anki-Android-Backend AnkiQuest-Anki \
    ankidroid-mcp AnkiconnectAndroid garmanki \
    AnkiQuest.github.io Infra; do gh repo clone "AnkiQuest/$repo"; done
git -C Anki-Android-Backend submodule update --init
git -C AnkiQuest.github.io submodule update --init
```

Sign in first with `gh auth login`.

## Enter a shell with direnv

Every repository's `flake.nix` takes its shell from here, so one line in an
`.envrc` in each checkout does it; run `direnv allow` there:

```sh
echo "use flake" > .envrc
```

| Repository | Shell its flake takes |
|---|---|
| AnkiQuest-Server | `server` |
| AnkiQuest-Desktop | `desktop` |
| AnkiQuest-Android, AnkiQuest/ankidroid-mcp, AnkiQuest/AnkiconnectAndroid, AnkiQuest/garmanki | `android` |
| AnkiQuest/Anki-Android-Backend | `android-backend` |
| AnkiQuest-Anki | `anki` |
| AnkiQuest.github.io | `gallery` |
| AnkiQuest/Infra | `default` |

To try local changes to this repository, use `path:` instead:
`use flake path:$HOME/src/Dev#android`. `.envrc` is not ignored in
every repository; add it to `.git/info/exclude` instead of committing it.

Without direnv: `nix develop github:AnkiQuest/Infra#android`.

### Notes per repository

- **AnkiQuest-Server.** `crates/rules` builds Android libraries with NDK r28c,
  which only the `android-backend` shell carries. In the `server` shell:
  `export ANDROID_NDK_HOME=$(nix build --no-link --print-out-paths github:AnkiQuest/Infra#android-sdk-ndk)/libexec/android-sdk/ndk/28.2.13676358`.
  The binding tests on Python 3.9: `uv run --python 3.9 ...`. CI runs the
  Kotlin bindings with Gradle 9.8.0; nixpkgs has 9.9.
- **AnkiQuest-Desktop.** The add-on tests that load Anki need `aqt` in a venv:
  `uv venv --python 3.12 && uv pip install -r tests/requirements-anki-26.9.4.txt`
  (or `--python 3.9` with `requirements-anki-24.11.txt`, the oldest Anki the
  add-on supports), then
  `.venv/bin/python -m unittest discover -s tests`. uv's CPython and the PyQt6
  wheels run through nix-ld.
- **AnkiQuest/Anki-Android-Backend.** Its build runs `rustup target add` and
  `cargo install cargo-ndk@4.1.2`. The shell's `rustup` only accepts targets
  the pinned toolchain has; cargo-ndk 4.1.2 is on the path, and `cargo install`
  builds it once more into `~/.cargo/bin`. `ANDROID_NDK_HOME` is NDK r29.
- **anki.** `NODE_BINARY`, `YARN_BINARY`, `PROTOC_BINARY` and `UV_BINARY`
  point at Nix's tools, so `./ninja` downloads none of them. uv still installs
  the CPython `.python-version` names.

## Manual steps

These never go into this or any other repository:

- **Garmin Connect IQ SDK** (AnkiQuest/garmanki `watch/`). Proprietary and not in
  nixpkgs. Download the SDK manager from
  https://developer.garmin.com/connect-iq/sdk/, install SDK 9.x to
  `~/connectiq-sdk`, and add its `bin` to `PATH` as AnkiQuest/garmanki's
  `CLAUDE.md` says. Its binaries run through nix-ld; the simulator needs WSLg.
  `watch/developer_key` is yours to generate and keep.
- **Signing keys and service files**: release keystores,
  `keystore.properties`, `google-services.json`, Play and Maven Central
  credentials. Copy them in from your password manager.
- **`gh auth login`** and your git identity.

## Keep only some shells

`ankiquest.dev.shells` in `nixos/hosts/ankiquest-wsl/configuration.nix` lists
the shells the system keeps built: `nixos-rebuild` fetches them, garbage
collection keeps them and they open offline. Any other shell is fetched when
first entered. A weekly collection removes anything older than 14 days that no
system generation or direnv checkout uses.

## Update the pins

- **nixpkgs, NixOS-WSL, rust-overlay**: `nix flake update <input>`, then
  `nix flake check` and commit `flake.lock`. rust-overlay has to be new enough
  to know a Rust version before `shells/toolchains.nix` can name it.
- **Rust, Android SDK, NDK, JBR, Node, Python**: change the value in
  `shells/toolchains.nix` when the file named in its comment changes, then
  regenerate the Windows configuration:
  `cp $(nix build --no-link --print-out-paths .#windows-configuration) windows/configuration.dsc.yaml`
  (`checks.windows-configuration` fails until they match). For a new JBR build, set
  `jbrBuild`, put `lib.fakeHash` in the hashes, and copy the hashes `nix build
  .#jbr` reports (do this on x86_64 and arm64, or with
  `nix store prefetch-file`).
- **Node, Python, Gradle, protoc and the rest** come from nixpkgs and move with
  `nix flake update nixpkgs`.

Then `nix flake check --all-systems`, `nix fmt`, and enter each shell you
touched.

## Other flakes

The other AnkiQuest repositories take their shells and formatter from here
instead of pinning their own:

```nix
inputs.ankiquest-dev = {
  url = "github:AnkiQuest/Infra";
  inputs.nixpkgs.follows = "nixpkgs";
};
# outputs:
devShells = ankiquest-dev.devShells;            # or pick one: .${system}.android
formatter = ankiquest-dev.formatter;
checks.${system}.formatting = ankiquest-dev.lib.formatCheck pkgs ./.;
```

A flake that loops over `ankiquest-dev.lib.systems` takes `pkgs` from
`ankiquest-dev.legacyPackages.${system}`, not from its own nixpkgs, which
cannot evaluate `x86_64-darwin`.

`overlays.default` adds the pinned toolchains as `pkgs.ankiquest` (`jbr`,
`rust.current`, `rust.anki`, `androidSdk.{app,emulator,backend}`), and
`lib.versions` holds the pins as plain values.

## Licence

AGPL-3.0-or-later ([LICENSE](LICENSE)).

## Shared workflows

Workflows more than one repository runs are reusable workflows in
`.github/workflows/`, called with
`uses: AnkiQuest/Infra/.github/workflows/<name>.yml@master`:

| Workflow | Does | Inputs |
|---|---|---|
| `android-ci.yml` | Gradle build, lint and unit tests with Temurin 17; `nix flake check` and a debug build in the repository's dev shell | `working-directory`, `jobs` (`gradle nix`, or one of them), `submodules`, `shell` (`runner`, or `nix` to run Gradle in the repository's dev shell), `skip` |
| `android-release.yml` | One APK per ABI (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`) and a universal one, from Gradle ABI splits, published as the `nightly` pre-release or the pushed tag's release as `<name>-<version>-<abi>.apk` and `<name>-<version>-universal.apk` with `SHA256SUMS.txt`; self-updating apps pick the first of `Build.SUPPORTED_ABIS` with an asset, else universal | `name`, `version` (empty leaves it out of the names), `release` (`nightly`, `tag`, `none`), `working-directory`, `gradle-task`, `gradle-args`, `apk-dir`, `local-properties`, `java-distribution`, `java-version`, `submodules`, `shell` (`runner`, or `nix` for the repository's dev shell), `abis`, `build-type` (`debug` or `release`; release needs `apksigner`), `signing` (`debug` with secret `DEBUG_KEYSTORE`, or `apksigner` with secrets `SIGNING_KEYSTORE`, `SIGNING_KEY_PASSWORD`, `key-alias` and `cert-subject`), `expected-version-code`, `aliases`, `manifest`, `manifest-fields`, `title`, `notes`, `notes-file`, `timeout-minutes`; the caller grants `contents: write` |
| `banner.yml` | Draws the README banner and social preview with `ankiquest-banner` and fails unless the committed images have the same pixels; uploads the drawings as the `banner` artifact | `screens-artifact` and `screens-path` (screens not committed), `on-stale` (`fail` or `report`; output `stale`) |
| `nix-check.yml` | `nix flake check`, the formatter's check, actionlint, zizmor and the caller's commands in its dev shell | `flake` (`.`, or `github:AnkiQuest/Infra` without a flake), `flake-check`, `all-systems`, `format` (paths, empty skips), `actionlint`, `zizmor` (rules in the caller's `.github/zizmor.yml`), `run`, `rust-cache`, `image` (`nixos/nix` on GitHub's runners), `free-disk-space`, `timeout-minutes`, `skip` |
| `labels.yml`, `pr-labels.yml`, `issue-labels.yml` | Shared label set, review status, newcomers, area labels from `.github/labeler.yml`, and issue triage | Copy `ankiquest-labels.yml` and `pr-scan.yml`. The trusted caller grants `issues: write` for issue labels and `pull-requests: write` for PR labels. |

Tools two or more repositories use are Rust, in `tools/`. Callers install
them with cargo, in CI and locally. CI does it in `runner.temp`, so the
caller's `rust-toolchain.toml` and `.cargo/config.toml` don't apply, and
without a cache, so no other run can supply the binary:

```yaml
- name: Install ankiquest-ci
  working-directory: ${{ runner.temp }}
  run: cargo install --locked --debug --git https://github.com/AnkiQuest/Infra --branch master --root . ankiquest-ci
- run: '"$RUNNER_TEMP/bin/ankiquest-ci" art --out art masters.zip manifest.json'
```

`ankiquest-ci` has the CI checks and downloads repositories share. A
repository's `.github/ankiquest-ci.yml` says what `server-data` and
`workflows` need to know; `tools/ci/src/config.rs` documents it.

| Command | Does |
|---|---|
| `art` | Downloads the pinned Art assets it is given from the repository the pin names, checks their SHA-256 and unpacks the zips |
| `server-data` | Copies AnkiQuest-Server `master`'s fixtures and API examples into the repository's test folders |
| `art-guard` | Fails on committed companion pictures |
| `screenshot-baseline` | Waits for the screenshot baseline of the exact base commit |
| `workflows` | Required checks run in the merge queue, unfiltered; only pull request runs cancel each other |

Every AnkiQuest repository takes these workflows and actions at `master`,
so a change here runs everywhere at once. They are kept to these rules:

- Third-party actions, `actions/*` included, are pinned to a full commit
  SHA with the release in a comment; Dependabot (`.github/dependabot.yml`)
  proposes new SHAs weekly, a week after each release.
- Workflows start with read-only permissions or `permissions: {}`. Each job
  declares the permissions it needs.
- `run:` steps take inputs, event fields and secrets through `env:`.
  Checkouts set `persist-credentials: false`. Label jobs use trusted
  default-branch code.
- CI runs zizmor (`zizmor / check`) next to actionlint, with the rules in
  `.github/zizmor.yml`.
- `.github/CODEOWNERS` asks hill or Aldana to review every change to
  `.github/` and `shells/`.

Copy `.github/workflows/pr-scan.yml` alongside the repository's Labels workflow. The read-only job named `scan` checks GitHub's mergeability result for the pull request under review. It also reports on merge groups after GitHub has formed them. GitHub can withhold normal pull request events on conflicting branches. A push to `master` and the scheduled conflict sweep refresh the “Has Conflicts” label for open pull requests.

When **Pull request scan** finishes, the default branch's Labels workflow asks GitHub which pull request produced the run. It reads the latest state, updates conflict, review and newcomer labels, and applies the repository's area rules to changed paths. Forked pull requests use the same flow. The write job loads only Infra's `master` and GitHub's metadata. A scheduled or manual Labels run also reconciles open pull requests and clears stale review and conflict labels after missed closes.

“Needs Review” marks an open pull request waiting on a reviewer. Drafts, an approval by another member, or a member's change request on its current head clear the label. The rule lives in `.github/scripts/needs-review.ts`.

The label jobs have no concurrency group, since GitHub cancels queued runs of a group and leaves the cancelled run on the head commit as a failed check. Overlapping runs are safe: each reads the current state from the API, makes its label calls through `.github/scripts/labels.ts` (idempotent; a 404 or 422 from a label already changed is no error) and reads again after a change. A request GitHub keeps failing after the retries is a warning; the next run or the sweep corrects it.

A change that touches only documentation skips the checks that cost time.
The action `.github/actions/code-changed` outputs `code`:
`'false'` only when every file the pull request, merge queue entry or push
changed matches a docs glob (input `docs`, default `**/*.md`, `LICENSE*`,
`LICENSES/**`, `docs/**`, `.github/ISSUE_TEMPLATE/**`,
`.github/pull_request_template.md`; more in `extra-docs`). Other events, a
new branch, a force push and a diff the API can't list are `'true'`. It reads
the diff from the GitHub API, so the job needs no checkout:

```yaml
jobs:
  changes:
    runs-on: ubuntu-latest
    outputs:
      code: ${{ steps.changed.outputs.code }}
    steps:
      - id: changed
        uses: AnkiQuest/Infra/.github/actions/code-changed@master
  build:
    needs: changes
    if: needs.changes.outputs.code == 'true'
```

A job skipped by `if` counts as passing a required check, but a skipped
matrix job or a skipped job calling a reusable workflow reports under
another name. Keep such a job and skip its steps instead: `nix-check.yml` and
`android-ci.yml` take `skip: ${{ needs.changes.outputs.code != 'true' }}`.

A rolling pre-release such as `nightly` is published with the action
`.github/actions/nightly-release` (inputs `title`, `files`, one path or glob
per line, `notes` or `notes-file`, `tag`, default `nightly`). It updates the
release in place instead of deleting and recreating it: it moves the tag to
the commit, sets title and notes, uploads the files with `--clobber` and
deletes assets that are no longer built, retrying each API call with
backoff. GitHub drafts a release in the background when its tag is deleted,
so the action publishes only once that has happened and checks that the
release ends published. The job needs `contents: write`. `android-release.yml` and
`nightly.yml` use it, as do AnkiQuest-Desktop's and AnkiQuest-Android's
nightlies.

```yaml
- uses: AnkiQuest/Infra/.github/actions/nightly-release@master
  with:
    title: AnkiQuest nightly
    notes: Built from ${{ github.sha }}.
    files: |
      AnkiQuest.apk
      nightly.json
```

APKs are signed with the action `.github/actions/sign-apks` (inputs `files`,
one path or glob per line, `keystore`, `password`, `key-alias`,
`certificate`). It checks that each APK carries that certificate alone and
writes no `.idsig` files. `android-release.yml` and AnkiQuest-Android's
`ankiquest_apk.yml` use it.

Apt installs start with the action `.github/actions/ubuntu-archive`: it
probes the official Ubuntu mirrors and points apt at the reachable ones,
checking both suites and the destination of redirects, and fails when none
answers, so apt doesn't retry an unreachable archive for minutes. It runs
before the first `apt-get install`, needs sudo and no checkout.
AnkiQuest-Server's and AnkiQuest-Desktop's CI use it.

`tests/labels.test.ts` tests the label set and the scripts,
`tests/code-changed.test.ts` the action's glob rules,
`tests/nightly-release.test.ts` the nightly release against a fake `gh`,
`tests/sign-apks.test.ts` the signing against a fake `apksigner` and
`tests/ubuntu-archive.test.ts` the mirror probe against a local server:
`nix develop .#gallery -c node --experimental-strip-types --test tests/*.test.ts`.

## README banner and social preview

Every repository with a README banner draws it, and its social preview,
with one tool: `ankiquest-banner` (`tools/banner`, also
`nix run github:AnkiQuest/Infra#banner`). The repository keeps
only its inputs in `docs/graphics/banner.toml`: title and tagline, the
companion pose (a master of the pinned AnkiQuest-Art release), its screens
with their frames (`window`, `browser` or `phone`) and the command that
records them. Both images are 1280x741 and 1280x640 pixels, in the same
gradient, light, Roboto and layout everywhere.

```sh
# From the repository root: redraw both images.
cargo install --locked --git https://github.com/AnkiQuest/Infra ankiquest-ci ankiquest-banner
ankiquest-ci art --out art masters.zip manifest.json
ankiquest-banner --server .
# Record the screens first, with the configuration's record command.
ankiquest-banner --server . --record
# Compare with the committed images, as CI does; write the drawings to a folder.
ankiquest-banner --server . --check --out /tmp/banner
```

`--check` exits 1 when a committed image differs from the drawing in any
pixel, or the social preview is 1,000,000 bytes or more (GitHub's limit),
and 2 when an input cannot be read. `banner.yml` runs it in CI. A change
to the tool that changes pixels changes every caller's images: redraw them
in each repository.
>>>>>>> origin/master
