#!/usr/bin/env bash
# Sorts paths, one per line on stdin, into docs and code: prints
# "docs<TAB>path" when the path matches one of the globs in $GLOBS (one per
# line; blank lines and lines starting with # are ignored), else
# "code<TAB>path". When $PATHS holds globs too, a path that is not docs
# and matches none of them is "other<TAB>path": a file the caller's jobs
# don't read.
#
# Globs: `*` and `?` stay within one directory, `**` spans directories and
# `**/` also matches no directory, so `**/*.md` matches README.md and
# a/b/c.md. Every other character is literal; there are no [classes].
set -euo pipefail

# shellcheck disable=SC2016 # literal characters, not expansions
readonly SPECIAL='\.+^$(){}|[]'

# One glob as an anchored extended regular expression.
glob_regex() {
  local glob=$1 regex='' char i
  for ((i = 0; i < ${#glob}; i++)); do
    char=${glob:i:1}
    if [[ ${glob:i:3} == '**/' ]]; then
      regex+='(.*/)?'
      i=$((i + 2))
    elif [[ ${glob:i:2} == '**' ]]; then
      regex+='.*'
      i=$((i + 1))
    elif [[ $char == '*' ]]; then
      regex+='[^/]*'
    elif [[ $char == '?' ]]; then
      regex+='[^/]'
    elif [[ $SPECIAL == *"$char"* ]]; then
      regex+="\\$char"
    else
      regex+=$char
    fi
  done
  printf '^%s$' "$regex"
}

# The regular expressions of the globs in $1, trimmed, without blank lines
# and comments, one per line.
regexes() {
  local glob
  while IFS= read -r glob; do
    glob=${glob#"${glob%%[![:space:]]*}"}
    glob=${glob%"${glob##*[![:space:]]}"}
    if [[ -z $glob || $glob == '#'* ]]; then
      continue
    fi
    glob_regex "$glob"
    echo
  done <<< "$1"
}

# Whether the path in $1 matches one of the regular expressions after it.
matches() {
  local path=$1 regex
  shift
  for regex in "$@"; do
    if [[ $path =~ $regex ]]; then
      return 0
    fi
  done
  return 1
}

mapfile -t docs < <(regexes "${GLOBS:-}")
mapfile -t paths < <(regexes "${PATHS:-}")

while IFS= read -r path; do
  if [[ -z $path ]]; then
    continue
  fi
  kind=code
  if matches "$path" "${docs[@]}"; then
    kind=docs
  elif ((${#paths[@]} > 0)) && ! matches "$path" "${paths[@]}"; then
    kind=other
  fi
  printf '%s\t%s\n' "$kind" "$path"
done
