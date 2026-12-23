#!/usr/bin/env bash
# Builds libobs and the OBS modules into build/obs, without the OBS window.
#
# Uses the configure presets of the pinned OBS release. The obs-browser module
# is off for now because it downloads Chromium.
# On Windows, run this from Git Bash.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

case "$(uname -s)" in
  MINGW* | MSYS*) preset=windows-x64 ;;
  Darwin)
    preset=macos
    # Ad-hoc signature, as in the OBS build script.
    export CODESIGN_IDENT="${CODESIGN_IDENT:--}"
    ;;
  Linux) preset=ubuntu ;; # development checks only; Linux is not supported
  *)
    echo "error: unsupported system $(uname -s)" >&2
    exit 1
    ;;
esac

args=(
  --preset "$preset"
  -B "$PWD/build/obs"
  -DENABLE_FRONTEND=OFF
  -DENABLE_SCRIPTING=OFF
  -DENABLE_BROWSER=OFF
)
if [[ $preset == macos ]]; then
  args+=(-DCMAKE_OSX_ARCHITECTURES="$(uname -m)")
elif [[ $preset == ubuntu ]]; then
  args+=(-DCMAKE_BUILD_TYPE=RelWithDebInfo -DCMAKE_INSTALL_LIBDIR=lib -DENABLE_VLC=OFF)
fi

(cd vendor/obs-studio && cmake "${args[@]}")
cmake --build build/obs --config RelWithDebInfo --parallel
