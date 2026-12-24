#!/usr/bin/env bash
# Makes the file that people download: an installer and a ZIP on Windows, a disk
# image on macOS. Run scripts/build-app.sh first. The result is in build/package.
#
# The files are not signed with a paid certificate, so Windows and macOS warn
# before the first start.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=build/package
rm -rf "$out"
mkdir -p "$out"

# Puts the licences into the folder $1 (requirements.md, section 9).
add_licences() {
  mkdir -p "$1"
  sed "s/@COMMIT@/$(git rev-parse HEAD)/" packaging/NOTICE.txt > "$1/NOTICE.txt"
  cp LICENSE "$1/LICENSE.txt"
  cp vendor/obs-studio/COPYING "$1/OBS-COPYING.txt"
  # OBS may leave these out of its copy of Chromium.
  local file
  for file in LICENSE.txt CREDITS.html; do
    cp vendor/obs-studio/.deps/cef_binary_*/"$file" "$1/CHROMIUM-$file" ||
      echo "warning: no $file of Chromium in the package" >&2
  done
  cargo tree --locked -p twinframe-studio --edges normal --prefix none \
    --no-dedupe --format '{p}: {l}' | sed 's/^\([^ ]* [^ ]*\) ([^)]*):/\1:/' |
    sort -u > "$1/RUST-PACKAGES.txt"
}

case "$(uname -s)" in
  MINGW* | MSYS*)
    name=TwinFrame-Studio-$version-windows-x64
    stage=$out/$name
    cp -R build/obs/rundir/RelWithDebInfo "$stage"
    find "$stage" -name '*.pdb' -delete
    add_licences "$stage/licences"
    (cd "$out" && 7z a -tzip "$name.zip" "$name" > /dev/null)
    # Without this, Git Bash changes the options into paths.
    MSYS2_ARG_CONV_EXCL='*' makensis -V2 "-DVERSION=$version" \
      "-DSOURCE=$(cygpath -w "$PWD/$stage")" \
      "-DOUTPUT=$(cygpath -w "$PWD/$out/$name-setup.exe")" packaging/windows.nsi
    rm -rf "$stage"
    ;;
  Darwin)
    name=TwinFrame-Studio-$version-macos-arm64
    stage=$out/$name
    app="$stage/TwinFrame Studio.app"
    mkdir -p "$stage"
    cp -R "build/TwinFrame Studio.app" "$stage/"
    add_licences "$app/Contents/Resources/licences"
    # The new files changed the signature.
    codesign --force --deep --sign - "$app"
    ln -s /Applications "$stage/Applications"
    hdiutil create -volname "TwinFrame Studio" -srcfolder "$stage" \
      -format UDZO "$out/$name.dmg"
    rm -rf "$stage"
    ;;
  *)
    echo "error: packages are only made on Windows and macOS" >&2
    exit 1
    ;;
esac

ls -l "$out"
