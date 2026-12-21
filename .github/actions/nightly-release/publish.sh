#!/usr/bin/env bash
# Publishes the files as release $TAG of $GITHUB_REPOSITORY at commit
# $TARGET, updating the release in place. gh's release commands read the
# repository from $GH_REPO, so the job needs no checkout. See action.yml.
set -euo pipefail

api="repos/$GITHUB_REPOSITORY"
body=$NOTES
if [[ -n $NOTES_FILE ]]; then
  body=$(<"$NOTES_FILE")
fi

# Record the rolling tag before deleting it. An unrelated untagged draft
# can look exactly like one left by a failed nightly, so only recover a
# draft carrying our marker. It is an HTML comment in the release notes.
# Git tag names cannot contain control characters. Quote the remaining
# characters that have special meaning inside the gh --jq string.
if [[ -z $TAG || $TAG =~ [[:cntrl:]] ]]; then
  echo "::error::invalid rolling release tag"
  exit 1
fi
marker="<!-- ankiquest-nightly-tag: $TAG -->"
body+=$'\n\n'"$marker"
jq_string() {
  local quoted=$1
  quoted=${quoted//\\/\\\\}
  quoted=${quoted//\"/\\\"}
  printf '"%s"' "$quoted"
}
tag_jq=$(jq_string "$TAG")
marker_jq=$(jq_string "$marker")

# The files, one path or glob per line, and their asset names.
paths=()
while read -r line; do
  [[ -n $line ]] || continue
  # shellcheck disable=SC2206 # the line is a glob
  paths+=($line)
done <<< "$FILES"
names=" ${paths[*]##*/} "

# Runs a GitHub API call up to four times, waiting longer after each failure.
# Tests set RETRY_WAITS to skip the waits.
retry() {
  local wait
  for wait in ${RETRY_WAITS-10 30 60}; do
    "$@" && return
    echo "::warning::$1 failed, retrying in ${wait}s"
    sleep "$wait"
  done
  "$@"
}

# Prefer the exact tag across all pages. The only other candidate is our
# own marked, untagged pre-release. Never guess which of several candidates
# belongs to this rolling release. Return 1 only when no candidate exists;
# API failures and ambiguity must not create another release.
locate() {
  local listed kind candidate
  local exact=() recovered=()
  listed=$(gh api --paginate "$api/releases?per_page=100" --jq "
    .[] | if .tag_name == $tag_jq then [\"exact\", .id] | @tsv
    elif .draft and .prerelease and (.tag_name | startswith(\"untagged-\"))
      and (((.body // \"\") | split(\"\\n\") | index($marker_jq)) != null)
      then [\"recovered\", .id] | @tsv
    else empty end") || return 2
  while IFS=$'\t' read -r kind candidate; do
    case "$kind" in
      exact) exact+=("$candidate") ;;
      recovered) recovered+=("$candidate") ;;
    esac
  done <<< "$listed"
  if ((${#exact[@]} == 1)); then
    id=${exact[0]}
  elif ((${#exact[@]} > 1 || ${#recovered[@]} > 1)); then
    echo "::error::ambiguous release identity for $TAG"
    return 2
  elif ((${#recovered[@]} == 1)); then
    id=${recovered[0]}
  else
    return 1
  fi
}
ensure() {
  local result
  locate && return 0
  result=$?
  [[ $result == 1 ]] || return "$result"
  gh api "$api/releases" -f tag_name="$TAG" -f target_commitish="$TARGET" -f name="$TITLE" \
    -f body="$body" -F prerelease=true -f make_latest=false > /dev/null && locate
}

# Mark an existing legacy release before deleting its tag, preserving its
# notes and publication state. If this API call fails, do not delete the tag.
mark() {
  local previous
  previous=$(gh api "$api/releases/$id" --jq '.body // ""') || return
  [[ $'\n'$previous$'\n' == *$'\n'$marker$'\n'* ]] && return 0
  gh api -X PATCH "$api/releases/$id" -f body="$previous"$'\n\n'"$marker" > /dev/null
}

# Moves the tag to $TARGET and sets the title and notes. GitHub refuses to
# move a tag with this token past commits that change workflows, so the tag
# is deleted and publish has the release API create it again at $TARGET.
# The release is an untagged draft in between. GitHub drafts the release in
# the background, so publish waits until it is a draft: publishing earlier
# lets the late draft undo it.
move() {
  { moved || { mark && untag && settle; }; } && publish && moved
}
untag() {
  gh api -X DELETE "$api/git/refs/tags/$TAG" || ! gh api "$api/git/ref/tags/$TAG" > /dev/null
}
settle() {
  retry drafted || echo "::warning::release $id is not a draft yet; publishing anyway"
}
drafted() {
  [[ $(gh api "$api/releases/$id" --jq .draft) == true ]]
}
publish() {
  gh api -X PATCH "$api/releases/$id" -f tag_name="$TAG" -f target_commitish="$TARGET" -f name="$TITLE" \
    -f body="$body" -F draft=false -F prerelease=true -f make_latest=false > /dev/null
}
moved() {
  [[ $(gh api "$api/git/ref/tags/$TAG" --jq .object.sha) == "$TARGET" ]]
}

# Deletes the assets that are not among the files.
prune() {
  local listed name
  listed=$(gh release view "$TAG" --json assets --jq '.assets[].name') || return
  for name in $listed; do
    if [[ $names != *" $name "* ]]; then
      gh release delete-asset "$TAG" "$name" --yes || return
    fi
  done
}

# Publishes the release again if GitHub drafted it after all, and checks
# again after the wait.
published() {
  local draft
  draft=$(gh api "$api/releases/$id" --jq .draft) || return
  [[ $draft == false ]] && return
  publish
  false
}

retry ensure
retry move
retry gh release upload "$TAG" "${paths[@]}" --clobber
retry prune
retry published
