#!/usr/bin/env bash
# Fetches the pinned OBS Studio source into vendor/obs-studio.
#
# A Git submodule cannot be used: this repository stores SHA-256 objects and
# OBS Studio stores SHA-1 objects, so the commit cannot be recorded as a link.
# On Windows, run this from Git Bash.
set -euo pipefail

OBS_TAG=33.0.3
OBS_COMMIT=f2aa9ce69caa7239ef26660b5889de4f53d9880e
OBS_URL=https://github.com/obsproject/obs-studio.git

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dest="$root/vendor/obs-studio"

if [[ ! -e "$dest/.git" ]]; then
  git init -q --object-format=sha1 "$dest"
  git -C "$dest" remote add origin "$OBS_URL"
fi

if [[ "$(git -C "$dest" rev-parse -q --verify HEAD || true)" != "$OBS_COMMIT" ]]; then
  if [[ -n "$(git -C "$dest" status --porcelain)" ]]; then
    echo "error: $dest has local changes; commit or remove them first" >&2
    exit 1
  fi
  git -C "$dest" fetch -q --depth 1 origin "refs/tags/$OBS_TAG:refs/tags/$OBS_TAG"
  actual=$(git -C "$dest" rev-parse "refs/tags/$OBS_TAG^{commit}")
  if [[ "$actual" != "$OBS_COMMIT" ]]; then
    echo "error: tag $OBS_TAG is $actual, expected $OBS_COMMIT" >&2
    exit 1
  fi
  git -C "$dest" checkout -q --detach "$OBS_COMMIT"
fi

git -C "$dest" submodule update -q --init --recursive --depth 1
echo "OBS Studio $OBS_TAG ($OBS_COMMIT) is ready in $dest"
