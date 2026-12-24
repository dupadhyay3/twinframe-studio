#!/usr/bin/env bash
# Builds libobs and the OBS modules into build/obs, without the OBS window.
#
# Uses the configure presets of the pinned OBS release. All systems download
# Chromium for the obs-browser module. On Linux, WITHOUT_BROWSER=1 leaves it out.
# On Windows, run this from Git Bash.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

case "$(uname -s)" in
  MINGW* | MSYS*)
    # shellcheck source=scripts/windows-arch.sh
    source scripts/windows-arch.sh
    preset=windows-$arch
    ;;
  Darwin)
    preset=macos
    # Ad-hoc signature, as in the OBS build script.
    export CODESIGN_IDENT="${CODESIGN_IDENT:--}"
    ;;
  Linux) preset=ubuntu ;;
  *)
    echo "error: unsupported system $(uname -s)" >&2
    exit 1
    ;;
esac

# The build files of OBS do this on Windows and macOS only.
fetch_chromium() {
  local url hash
  read -r url hash chromium < <(python3 - << 'PYTHON'
import json
presets = json.load(open("vendor/obs-studio/CMakePresets.json"))["configurePresets"]
preset = next(preset for preset in presets if preset["name"] == "dependencies")
cef = preset["vendor"]["obsproject.com/obs-studio"]["dependencies"]["cef"]
name = f"cef_binary_{cef['version']}_linux_x86_64"
file = f"{name}_v{cef['revision']['ubuntu-x86_64']}.tar.xz"
print(f"{cef['baseUrl']}/{file}", cef["hashes"]["ubuntu-x86_64"], name)
PYTHON
  )
  chromium=$PWD/vendor/obs-studio/.deps/$chromium
  if [[ -d $chromium ]]; then
    return
  fi
  mkdir -p "$chromium.part"
  curl --fail --silent --show-error --location --retry 3 --output "$chromium.tar.xz" "$url"
  sha256sum --check <<< "$hash  $chromium.tar.xz"
  tar --extract --strip-components 1 --file "$chromium.tar.xz" --directory "$chromium.part"
  rm "$chromium.tar.xz"
  mv "$chromium.part" "$chromium"
}

# Ubuntu has no package of the library that obs-webrtc uses for WHIP. This is the
# version of the OBS downloads for the other systems.
build_webrtc() {
  local commit=4e4f4892dccb2a57fe3a490d0c9d958de4244e74 source
  source=$PWD/vendor/obs-studio/.deps/libdatachannel-source
  webrtc=$PWD/vendor/obs-studio/.deps/libdatachannel-$commit
  if [[ -d $webrtc ]]; then
    return
  fi
  rm -rf "$source"
  git init -q --object-format=sha1 "$source"
  git -C "$source" fetch -q --depth 1 \
    https://github.com/paullouisageneau/libdatachannel.git "$commit"
  git -C "$source" checkout -q --detach FETCH_HEAD
  git -C "$source" submodule update -q --init --recursive --depth 1
  cmake -S "$source" -B "$source/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DNO_WEBSOCKET=ON \
    -DNO_TESTS=ON -DNO_EXAMPLES=ON -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    -DCMAKE_INSTALL_PREFIX="$webrtc.part" -DCMAKE_INSTALL_LIBDIR=lib
  cmake --build "$source/build" --parallel
  cmake --install "$source/build"
  # A static library needs these, but the installed files do not look for them.
  sed -i '1i find_package(Threads REQUIRED)\nfind_package(OpenSSL REQUIRED)' \
    "$webrtc.part/lib/cmake/LibDataChannel/LibDataChannelConfig.cmake"
  mv "$webrtc.part" "$webrtc"
  rm -rf "$source"
}

args=(
  --preset "$preset"
  -B "$PWD/build/obs"
  -DENABLE_FRONTEND=OFF
  -DCMAKE_PROJECT_TOP_LEVEL_INCLUDES="$PWD/scripts/obs-scripting.cmake"
)
# OBS has no Lua and no matching Python for Windows on ARM.
if [[ $preset != windows-arm64 ]]; then
  args+=(-DENABLE_SCRIPTING=ON)
fi
if [[ $preset == macos ]]; then
  args+=(-DCMAKE_OSX_ARCHITECTURES="$(uname -m)")
elif [[ $preset == ubuntu ]]; then
  # The ALSA input crashes the app when it is removed while its device is missing
  # (decision 59). The PulseAudio one finds the same microphones.
  args+=(-DCMAKE_BUILD_TYPE=RelWithDebInfo -DCMAKE_INSTALL_LIBDIR=lib -DENABLE_VLC=OFF
    -DENABLE_ALSA=OFF)
fi

if [[ $preset == ubuntu ]]; then
  build_webrtc
  args+=(-DENABLE_WEBRTC=ON -DLibDataChannel_ROOT="$webrtc")
  if [[ -n ${WITHOUT_BROWSER:-} ]]; then
    args+=(-DENABLE_BROWSER=OFF)
  else
    fetch_chromium
    args+=(-DENABLE_BROWSER=ON -DCEF_ROOT_DIR="$chromium")
  fi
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
  windows-*) helpers=obs-browser-helper ;;
  macos) helpers="browser-helper browser-helper_gpu browser-helper_plugin browser-helper_renderer" ;;
  *) helpers=browser-helper ;;
esac
if [[ -n ${WITHOUT_BROWSER:-} ]]; then
  helpers=""
fi
for helper in $helpers; do
  cmake --build build/obs --config RelWithDebInfo --parallel --target "$helper"
done

# OBS copies these when it builds its window. `obs.dll` does not load without
# them. The digit leaves out the Qt of OBS, which would replace that of the app.
if [[ $preset == windows-* ]]; then
  cp vendor/obs-studio/.deps/obs-deps-[0-9]*-"$arch"/bin/*.dll \
    build/obs/rundir/RelWithDebInfo/bin/64bit/
fi
