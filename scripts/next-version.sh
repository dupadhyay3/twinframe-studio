#!/usr/bin/env bash
# Prints the version of the next release: the last number goes up by one, unless
# you give a version. Prints nothing if CHANGELOG.md has no change for users
# under "Unreleased".
#
# Usage: scripts/next-version.sh [VERSION]
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
current=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

changes=$(awk '/^## / { inside = $0 == "## [Unreleased]"; next }
  inside && /^- / && !/^- Development:/' CHANGELOG.md)
if [[ -z $changes ]]; then
  echo "No release: CHANGELOG.md has no change for users under Unreleased." >&2
  exit 0
fi

next=${1:-${current%.*}.$((${current##*.} + 1))}
if [[ ! $next =~ ^(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}$ ]]; then
  echo "error: $next is not a version such as 1.2.3" >&2
  exit 1
fi
if [[ $next == "$current" || $(printf '%s\n' "$current" "$next" | sort -V | tail -1) != "$next" ]]; then
  echo "error: $next is not newer than $current" >&2
  exit 1
fi
if git rev-parse -q --verify "refs/tags/v$next" > /dev/null; then
  echo "error: v$next exists already" >&2
  exit 1
fi
echo "$next"
