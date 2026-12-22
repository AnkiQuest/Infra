#!/usr/bin/env bash
# Logic for backend-bump.yml: finding the newest backend release of
# AnkiQuest/Anki-Android-Backend and moving the app to it: ankiBackend in
# gradle/libs.versions.toml and the SHA-256 of every file Gradle downloads
# in gradle/verification-metadata.xml.
#
# usage:
#   backend-bump.sh latest                  newest released version
#   backend-bump.sh bump <version> <app>    edit both files in the checkout <app>
#
# Needs gh, signed in.
set -euo pipefail
# The same file order on every machine
export LC_ALL=C

REPO=AnkiQuest/Anki-Android-Backend
# Each module and its main file's extension
MODULES=(ankiquest-android-backend-testing:jar ankiquest-backend-android:aar ankiquest-backend-core:jar)

case "${1:-}" in
  latest)
    # A release appears with all its files, so the newest one is complete
    version=$(gh api --paginate "repos/$REPO/releases" \
      --jq '.[] | select((.draft or .prerelease) | not) | .tag_name | select(test("^v.+-ankiquest\\.[0-9]+$")) | ltrimstr("v")' \
      | sort -Vr | sed -n 1p)
    if [ -z "$version" ]; then
      echo "::error::$REPO has no backend release" >&2
      exit 1
    fi
    echo "$version"
    ;;
  bump)
    version=$2
    toml=$3/gradle/libs.versions.toml
    metadata=$3/gradle/verification-metadata.xml
    if [ "$(grep -c "^ankiBackend = '" "$toml")" != 1 ]; then
      echo "no single ankiBackend line in $toml" >&2
      exit 1
    fi
    if [ "$(grep -c '^   </\?components>$' "$metadata")" != 2 ]; then
      echo "no single components block in $metadata" >&2
      exit 1
    fi

    release=$(mktemp -d)
    trap 'rm -rf "$release"' EXIT
    gh release download "v$version" --repo "$REPO" --dir "$release"
    components=$release/components
    (cd "$release" && sha256sum --check --strict --quiet SHA256SUMS)
    for entry in "${MODULES[@]}"; do
      module=${entry%:*}
      echo "      <component group=\"org.ankiquest\" name=\"$module\" version=\"$version\">"
      for suffix in -javadoc.jar -sources.jar ".${entry#*:}" .module .pom; do
        name=$module-$version$suffix
        # sha256sum passes a file that SHA256SUMS does not list
        if ! [ -f "$release/$name" ] || ! grep -Eq "^[0-9a-f]{64} [ *]${name//./\\.}\$" "$release/SHA256SUMS"; then
          echo "::error::release v$version or its SHA256SUMS has no $name" >&2
          exit 1
        fi
        # Gradle reads the .module file, never the .pom; the IDE also downloads
        # the sources and Javadoc
        if [ "$suffix" = .pom ]; then continue; fi
        # Only what the release workflow built from master
        gh attestation verify "$release/$name" --repo "$REPO" \
          --signer-workflow "$REPO/.github/workflows/build-release.yml" --source-ref refs/heads/master >&2
        sum=$(sha256sum < "$release/$name")
        echo "         <artifact name=\"$name\">"
        echo "            <sha256 value=\"${sum%% *}\"/>"
        echo "         </artifact>"
      done
      echo "      </component>"
    done > "$components"

    sed -i "s/^ankiBackend = '[^']*'/ankiBackend = '$version'/" "$toml"
    # Replace what is between <components> and </components>
    sed -i -e "/^   <components>\$/r $components" -e '/^   <components>$/,/^   <\/components>$/{//!d}' "$metadata"
    ;;
  *)
    echo "usage: backend-bump.sh latest | bump <version> <app>" >&2
    exit 2
    ;;
esac
