#!/usr/bin/env bash
# Prints the text of the release on GitHub: packaging/release-notes.md, and
# below it what CHANGELOG.md says about the version in Cargo.toml.
#
# With a folder, it also checks that the installer of each system is in there,
# because the text links to them.
#
# Usage: scripts/release-notes.sh [FOLDER]
set -euo pipefail

folder=${1:+$(cd "$1" && pwd)}
cd "$(dirname "${BASH_SOURCE[0]}")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
repository=${GITHUB_REPOSITORY:-dupadhyay3/twinframe-studio}
page=https://github.com/$repository

changes=$(awk -v heading="## [$version] - " '
  /^## / { inside = index($0, heading) == 1; next }
  inside' CHANGELOG.md)
if [[ -z ${changes//[[:space:]]/} ]]; then
  echo "error: CHANGELOG.md has no dated section for version $version" >&2
  exit 1
fi

text=$(sed "s|@FILES@|$page/releases/download/v$version|g
  s|@REPOSITORY@|$repository|g
  s|@VERSION@|$version|g" packaging/release-notes.md)

if [[ -n $folder ]]; then
  for file in $(grep -o '\[TwinFrame-Studio-[^]]*' <<< "$text" | tr -d '['); do
    if [[ ! -s $folder/$file ]]; then
      echo "error: $file is missing" >&2
      exit 1
    fi
  done
fi

printf '%s\n' "$text"
# Links to files of this repository do not work on the page of a release.
sed "s|](docs/|]($page/blob/v$version/docs/|g" <<< "$changes"
