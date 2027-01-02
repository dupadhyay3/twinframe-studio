#!/usr/bin/env bash
# Makes the commit of a release: sets the version in Cargo.toml and Cargo.lock, and
# moves what is under "Unreleased" in CHANGELOG.md to the new version.
#
# Each computer that builds a release makes this commit for itself. The same time,
# in seconds since 1970, gives the same commit everywhere.
#
# Usage: scripts/bump-version.sh VERSION TIME
#
# The programs for `awk` are in single quotes on purpose: $0 is a line of the file.
# shellcheck disable=SC2016
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
version=$1
time=$2
old=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Linux and Windows, or macOS.
date=$(date -u -d "@$time" +%Y-%m-%d 2> /dev/null || date -u -r "$time" +%Y-%m-%d)

# Not `sed -i`, which macOS has with other options.
change() {
  local file=$1
  shift
  awk "$@" "$file" > "$file.new"
  cat "$file.new" > "$file"
  rm "$file.new"
}
change Cargo.toml -v old="version = \"$old\"" -v new="version = \"$version\"" \
  '!done && $0 == old { $0 = new; done = 1 } { print }'
# Only the packages of this repository, which have a folder in `crates`.
names=$(sed -n 's/^name = "\(.*\)"/\1/p' crates/*/Cargo.toml | tr '\n' ' ')
change Cargo.lock -v names=" $names" -v old="version = \"$old\"" -v new="version = \"$version\"" '
  own && $0 == old { $0 = new }
  { own = /^name = / && index(names, " " substr($3, 2, length($3) - 2) " "); print }'
change CHANGELOG.md -v heading="## [$version] - $date" \
  '{ print } $0 == "## [Unreleased]" { print ""; print heading }'

bot="github-actions[bot]"
email="41898282+$bot@users.noreply.github.com"
GIT_AUTHOR_DATE="$time +0000" GIT_COMMITTER_DATE="$time +0000" \
  GIT_AUTHOR_NAME=$bot GIT_COMMITTER_NAME=$bot \
  GIT_AUTHOR_EMAIL=$email GIT_COMMITTER_EMAIL=$email \
  git commit --quiet --no-gpg-sign --message "chore(release): $version" \
  Cargo.toml Cargo.lock CHANGELOG.md
echo "$version: $(git rev-parse HEAD)"
