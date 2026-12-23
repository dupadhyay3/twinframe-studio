#!/usr/bin/env bash
# Builds libobs and the OBS modules into build/obs, without the OBS window.
#
# Uses the configure presets of the pinned OBS release. The obs-browser module
# downloads Chromium on Windows and macOS; the Linux checks go without it.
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
  -DENABLE_SCRIPTING=ON
  -DCMAKE_PROJECT_TOP_LEVEL_INCLUDES="$PWD/scripts/obs-scripting.cmake"
)
if [[ $preset == macos ]]; then
  args+=(-DCMAKE_OSX_ARCHITECTURES="$(uname -m)")
elif [[ $preset == ubuntu ]]; then
  args+=(-DCMAKE_BUILD_TYPE=RelWithDebInfo -DCMAKE_INSTALL_LIBDIR=lib -DENABLE_VLC=OFF)
fi

if [[ $preset == ubuntu ]]; then
  args+=(-DENABLE_BROWSER=OFF)
  # FFmpeg uses this copy of the library. With another one in the same program,
  # both corrupt the memory of the other.
  srt="$(ldconfig -p | awk '/libsrt-gnutls\.so/ { print $NF; exit }')"
  if [[ -n $srt ]]; then
    args+=(-DLibsrt_LIBRARY="$srt")
  fi
else
  args+=(-DENABLE_BROWSER=ON)
fi

(cd vendor/obs-studio && cmake "${args[@]}")
cmake --build build/obs --config RelWithDebInfo --parallel

# The programs that show the pages are normally built with the OBS window.
case $preset in
  windows-x64) helpers=obs-browser-helper ;;
  macos) helpers="browser-helper browser-helper_gpu browser-helper_plugin browser-helper_renderer" ;;
  *) helpers="" ;;
esac
for helper in $helpers; do
  cmake --build build/obs --config RelWithDebInfo --parallel --target "$helper"
done

# OBS copies these when it builds its window. `obs.dll` does not load without
# them. The digit leaves out the Qt of OBS, which would replace that of the app.
if [[ $preset == windows-x64 ]]; then
  cp vendor/obs-studio/.deps/obs-deps-[0-9]*-x64/bin/*.dll \
    build/obs/rundir/RelWithDebInfo/bin/64bit/
fi
