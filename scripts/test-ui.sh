#!/usr/bin/env bash
# Clicks every button of the interface, and checks that the app understands what
# each one sends. Needs the tools of the system's Qt on Ubuntu, and
# scripts/build-app.sh first.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
out=build/test-ui
mkdir -p "$out"
# In UTF-8, because the commands can have any name in them.
LC_ALL=C.UTF-8 QT_QPA_PLATFORM=offscreen /usr/lib/qt6/bin/qmltestrunner -input ui/tests \
  > "$out/log.txt" 2>&1 || {
  grep -A2 '^FAIL\|^XPASS\|rror' "$out/log.txt"
  exit 1
}
grep '^Totals' "$out/log.txt"
sed -n 's/.*COMMAND //p' "$out/log.txt" > "$out/commands.txt"
TWINFRAME_COMMANDS=$PWD/$out/commands.txt cargo test -p twinframe-studio --locked
