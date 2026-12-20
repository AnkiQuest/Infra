## This repository

AnkiQuest.github.io holds Art, every companion picture, under `art/`, and the AnkiQuest art gallery on GitHub Pages (coming). Art moved here from AnkiQuest-Art with its history and tags.

- **Art** (`art/`): the masters, the archive, `manifest.json` (which file each pose uses, with framing, licence and credit), `poses.json` (every pose and its fallback), `companions.json`, the generation records under `docs/`, and `tools/` (`art-check`, `art-export`, `release`). Paths in `art/` are relative to it, and its tools run from it.
- **Masters** are `art/<companion folder>/<pose>.png`. A picture several poses share is named after its main pose and listed for the others in `manifest.json`. Never two files with the same bytes, in the archive or not.
- **Archive.** Move a retired original to `art/archive/<companion>/`. Record its source and SHA-256 in the folder's README and its entry in `manifest.json`'s `archive.retired`. Keep the individual pictures from a review sheet and discard the composite.
- **Exports** are made only by `art/tools/art-export` and published by the `art-release` workflow as `art-<N>`, carrying on AnkiQuest-Art's numbering. Never commit an exported copy. Releases reach the other repositories through AnkiQuest/Infra's art-pins workflow, as `chore(art): use Art release <tag>` commits.
- **The gallery builds from the pinned release.** The build downloads the masters, archive, `manifest.json` and `poses.json` of the Art release pinned in `ankiquest-art.json` and makes the previews, not from `art/`. AnkiQuest/Infra's art-pins workflow updates the pin. Pictures live only under `art/`.
- **Companions come from server master.** The live and planned companions and the moods come from AnkiQuest-Server `master`'s `tests/fixtures/`, cloned into `server/` at build time (not a submodule); the `pages` workflow runs daily to pick up server changes.
- **Checks to run** before pushing: for the gallery, `nix develop -c npm test` and `nix develop -c node src/build.ts server .art _site`, after cloning the fixtures as the README says; for Art, in `art/`, `cargo run --locked --manifest-path tools/art-check/Cargo.toml -- .` and `cargo test` in each tool.
- **Pages** are TypeScript, as the server's web pages are.
