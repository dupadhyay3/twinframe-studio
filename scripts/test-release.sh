#!/usr/bin/env bash
# Tests the scripts that make a release, in a repository of its own and with a
# stand-in for `gh`. Nothing leaves this computer.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@localhost
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@localhost
export GITHUB_REPOSITORY=test/test

expect() {
  if [[ $2 != "$3" ]]; then
    echo "FAILED: $1: got \"$2\" instead of \"$3\"" >&2
    exit 1
  fi
  echo "ok: $1"
}
fails() {
  if "${@:2}" > /dev/null 2>&1; then
    echo "FAILED: $1: it worked" >&2
    exit 1
  fi
  echo "ok: $1"
}

# Writes down what it is asked, and knows a release after making it.
mkdir "$folder/bin"
cat > "$folder/bin/gh" << 'GH'
#!/usr/bin/env bash
if [[ $2 == view ]]; then
  test -e "$GH_LOG.made"
else
  echo "$2 $3" >> "$GH_LOG"
  if [[ -n ${GH_BREAKS:-} ]]; then exit 1; fi
  touch "$GH_LOG.made"
fi
GH
chmod +x "$folder/bin/gh"
export PATH="$folder/bin:$PATH" GH_LOG=$folder/gh.log

# A repository like this one, at version 1.2.9.
git init -q --bare -b main "$folder/origin"
git clone -q "$folder/origin" "$folder/work" 2> /dev/null
cp -R scripts packaging Cargo.toml Cargo.lock "$folder/work/"
for crate in crates/*/; do
  mkdir -p "$folder/work/$crate"
  cp "$crate/Cargo.toml" "$folder/work/$crate"
done
cd "$folder/work"
current=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
for file in Cargo.toml Cargo.lock; do
  sed "s/^version = \"$current\"/version = \"1.2.9\"/" "$file" > "$file.new"
  mv "$file.new" "$file"
done
changelog() {
  printf '# Changelog\n\n## [Unreleased]\n\n### Changed\n\n%s\n\n## [1.2.9] - 2026-01-01\n\n- Old\n' \
    "$1" > CHANGELOG.md
}
save() {
  git add -A
  git commit -q -m "$1"
  git push -q origin HEAD:main
}
changelog "- Development: tests"
git checkout -q -B main
save "first"

expect "no release for work that users cannot see" "$(scripts/next-version.sh 2> /dev/null)" ""
changelog "- A new thing"
save "second"
expect "the last number goes up" "$(scripts/next-version.sh)" 1.2.10
expect "another version by hand" "$(scripts/next-version.sh 1.3.0)" 1.3.0
fails "not an older version" scripts/next-version.sh 1.2.8
fails "not the same version" scripts/next-version.sh 1.2.9
fails "only three numbers" scripts/next-version.sh 1.3
git tag v1.2.10
fails "not a version that has a tag" scripts/next-version.sh
git tag -d v1.2.10 > /dev/null

# Two computers make the same commit.
git clone -q "$folder/origin" "$folder/other"
packages=$(grep -c '^version = "1.2.9"$' Cargo.lock)
scripts/bump-version.sh 1.2.10 1800000000
(cd "$folder/other" && scripts/bump-version.sh 1.2.10 1800000000 > /dev/null)
expect "the same commit everywhere" "$(git -C "$folder/other" rev-parse HEAD)" "$(git rev-parse HEAD)"
expect "every package in Cargo.lock" "$(grep -c '^version = "1.2.10"$' Cargo.lock)" "$packages"
expect "the changelog" "$(sed -n 3,7p CHANGELOG.md | tr '\n' '|')" \
  "## [Unreleased]||## [1.2.10] - 2027-01-15||### Changed|"
expect "no release right after one" "$(scripts/next-version.sh 2> /dev/null)" ""

files=$folder/files
mkdir "$files"
fails "no release without installers" scripts/publish-release.sh "$files"
expect "and nothing is public" "$(git ls-remote origin refs/tags/v1.2.10)" ""
for file in windows-x64-setup.exe windows-arm64-setup.exe macos-arm64.dmg ubuntu-26.04-amd64.deb; do
  echo "$file" > "$files/TwinFrame-Studio-1.2.10-$file"
done

# Someone else was faster.
git -C "$folder/other" reset -q --hard HEAD^
git -C "$folder/other" commit -q --allow-empty -m "faster"
git -C "$folder/other" push -q origin HEAD:main
scripts/publish-release.sh "$files" > /dev/null 2>&1
expect "newer changes on main make the release" "$(cat "$GH_LOG" 2> /dev/null)" ""
expect "without a tag" "$(git ls-remote origin refs/tags/v1.2.10)" ""

git push -q --force origin "HEAD^:refs/heads/main"
GH_BREAKS=1 fails "GitHub is down after the push" scripts/publish-release.sh "$files"
expect "the tag is there" "$(git ls-remote origin refs/tags/v1.2.10 | cut -f1)" "$(git rev-parse HEAD)"
expect "and main too" "$(git ls-remote origin refs/heads/main | cut -f1)" "$(git rev-parse HEAD)"
rm "$GH_LOG"
scripts/publish-release.sh "$files" > /dev/null 2>&1
expect "a second try goes on" "$(cat "$GH_LOG")" "create v1.2.10"
expect "with checksums" "$(wc -l < "$files/SHA256SUMS.txt" | tr -d ' ')" 4
echo "All tests of the release passed."
