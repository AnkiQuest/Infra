#!/usr/bin/env bash
# Logic for backend-bump.yml: finding the newest published backend version,
# waiting for Maven Central to serve it, and the pin edit in the app's
# gradle/libs.versions.toml.
#
# usage:
#   backend-bump.sh latest          newest version served for the artefacts
#   backend-bump.sh wait <version>  poll until that version's poms are served
#   backend-bump.sh bump <version> <toml>   edit ankiBackend in place
set -euo pipefail

GROUP=org.ankiquest
# The repository path of the group: org/ankiquest
GROUP_PATH=${GROUP//.//}
# Android's version catalog uses only these three coordinates.
ANDROID="ankiquest-backend-android"
CORE="ankiquest-backend-core"
TESTING="ankiquest-android-backend-testing"
# How long `wait` polls; the check runs it with 0
WAIT_MINUTES=${WAIT_MINUTES:-20}

maven_request() { # <repository path> [curl options]
  local path=$1
  shift
  local base response
  for base in https://repo1.maven.org/maven2 https://repo.maven.apache.org/maven2; do
    # curl -f still accepts redirects. Require exactly HTTP 200 before
    # treating the requested metadata or POM as available.
    if response=$(curl -fs --connect-timeout 5 --max-time 15 --write-out '\n%{http_code}' "$@" "$base/$path") &&
      [ "${response##*$'\n'}" = 200 ]; then
      printf '%s\n' "${response%$'\n'*}"
      return 0
    fi
  done
  return 1
}

versions() { # <coordinate> -> prints every version its metadata lists
  maven_request "$GROUP_PATH/$1/maven-metadata.xml" \
    | sed -n 's:.*<version>\(.*\)</version>.*:\1:p'
}

served() { # <version> -> succeeds when all three artefacts' poms are served
  local coord
  for coord in "$ANDROID" "$CORE" "$TESTING"; do
    maven_request "$GROUP_PATH/$coord/$1/$coord-$1.pom" --head > /dev/null || return 1
  done
}

case "${1:-}" in
  latest)
    # Newest first; a version missing an artefact (a cancelled publish
    # run) is skipped
    if ! available=$(versions "$ANDROID" | sort -uVr); then
      echo "::error::Could not list backend versions from Maven Central" >&2
      exit 1
    fi
    while IFS= read -r version; do
      [ -n "$version" ] || continue
      if served "$version"; then
        echo "$version"
        exit 0
      fi
    done <<< "$available"
    echo "::error::No complete backend version is served by Maven Central" >&2
    exit 1
    ;;
  wait)
    version=$2
    deadline=$(( $(date +%s) + WAIT_MINUTES * 60 ))
    while true; do
      if served "$version"; then
        echo "Maven Central serves $version"
        exit 0
      fi
      if [ "$(date +%s)" -ge "$deadline" ]; then
        echo "::error::Maven Central does not serve $version after $WAIT_MINUTES minutes" >&2
        exit 1
      fi
      sleep 15
    done
    ;;
  bump)
    version=$2
    toml=$3
    if [ "$(grep -c "^ankiBackend = '" "$toml")" != 1 ]; then
      echo "no single ankiBackend line in $toml" >&2
      exit 1
    fi
    sed -i "s/^ankiBackend = '[^']*'/ankiBackend = '$version'/" "$toml"
    ;;
  *)
    echo "usage: backend-bump.sh latest | wait <version> | bump <version> <toml>" >&2
    exit 2
    ;;
esac
