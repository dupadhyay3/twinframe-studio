#!/usr/bin/env bash
# Publishes the release that scripts/bump-version.sh has committed: puts the commit
# on `main` with its tag, and makes the release on GitHub with the installers in
# FOLDER, their checksums and the changelog. GitHub Actions runs this after all
# builds are green. It can run again if it was interrupted.
#
# Usage: scripts/publish-release.sh FOLDER
set -euo pipefail

folder=$(cd "$1" && pwd)
cd "$(dirname "${BASH_SOURCE[0]}")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
tag=v$version
commit=$(git rev-parse HEAD)

# Before anything is public: this fails if an installer is missing.
notes=$(mktemp)
scripts/release-notes.sh "$folder" > "$notes"
(cd "$folder" && rm -f SHA256SUMS.txt && sha256sum -- * > "$notes.sums" && mv "$notes.sums" SHA256SUMS.txt)

existing=$(git ls-remote origin "refs/tags/$tag" | cut -f1)
if [[ -z $existing ]]; then
  # Both or none.
  if ! git push --atomic origin "HEAD:refs/heads/main" "HEAD:refs/tags/$tag"; then
    main=$(git ls-remote origin refs/heads/main | cut -f1)
    if [[ -n $main && $main != "$(git rev-parse HEAD^)" ]]; then
      echo "::notice::main has newer changes. Their build makes the release."
      exit 0
    fi
    exit 1
  fi
elif [[ $existing != "$commit" ]]; then
  echo "error: $tag exists already, for another commit" >&2
  exit 1
fi

export GH_REPO=${GITHUB_REPOSITORY:-dupadhyay3/twinframe-studio}
title="TwinFrame Studio $version"
if gh release view "$tag" > /dev/null 2>&1; then
  gh release upload "$tag" --clobber "$folder"/*
  gh release edit "$tag" --title "$title" --notes-file "$notes" --draft=false --latest
else
  gh release create "$tag" --verify-tag --title "$title" --notes-file "$notes" --latest "$folder"/*
fi
