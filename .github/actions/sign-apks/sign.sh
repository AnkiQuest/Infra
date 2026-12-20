#!/usr/bin/env bash
# Signs the APKs in $FILES with the key $KEY_ALIAS and checks them. See
# action.yml.
set -euo pipefail

: "${CERTIFICATE:?the certificate input is empty}"

# The first API level that reads each signature scheme: v2, v3 and v3.1.
SCHEME_APIS="24 28 33"

if [[ -z $KEYSTORE ]]; then
  if [[ $GITHUB_REF_TYPE == tag ]]; then
    echo "::error::the release keystore is required to sign a release"
    exit 1
  fi
  echo "::warning::no release keystore: the APKs keep Gradle's signature"
  exit 0
fi

# The APKs, one path or glob per line.
shopt -s nullglob
apks=()
while read -r line; do
  # shellcheck disable=SC2206 # the line is a glob
  apks+=($line)
done <<< "$FILES"
if ((${#apks[@]} == 0)); then
  echo "::error::no APK matches: $FILES"
  exit 1
fi

apksigner=$(find "$ANDROID_HOME/build-tools" -mindepth 2 -maxdepth 2 -name apksigner | sort -V | tail -1)
keystore=$(mktemp "$RUNNER_TEMP/release.XXXXXX")
trap 'rm -f "$keystore"' EXIT
printf '%s' "$KEYSTORE" | base64 --decode > "$keystore"

for apk in "${apks[@]}"; do
  "$apksigner" sign --ks "$keystore" --ks-key-alias "$KEY_ALIAS" --ks-pass env:KEY_PASSWORD \
    --v4-signing-enabled false "$apk"
  "$apksigner" verify "$apk"

  # The verifier reports the newest signer of a range, so check each
  # scheme's first API level: one certificate, and the expected one.
  for api in $SCHEME_APIS; do
    printed=$("$apksigner" verify --min-sdk-version "$api" --max-sdk-version "$api" --print-certs "$apk")
    digests=$(awk '/^(V[^ ]+ )?Signer.*certificate SHA-256 digest:/ {print $NF}' <<< "$printed" | sort -u)
    if [[ $(wc -w <<< "$digests") -ne 1 ]] || ! grep -qF -- "$CERTIFICATE" <<< "$printed"; then
      echo "::error::$apk on Android API $api must be signed by $CERTIFICATE alone"
      exit 1
    fi
  done
done
echo "signed=true" >> "$GITHUB_OUTPUT"
