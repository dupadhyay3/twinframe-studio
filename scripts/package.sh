#!/usr/bin/env bash
# Makes the file that people download: an installer on Windows, a disk image on
# macOS, a .deb package for Ubuntu 26.04 on Linux. Run scripts/build-app.sh first.
# The result is in build/package.
#
# The installer for Windows is signed if a certificate is set up (docs/signing.md).
# Otherwise Windows warns before the first start, as macOS always does.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
publisher=$(< packaging/publisher.txt)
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

# Everything is in a folder of its own, so OBS Studio can be installed as well.
package_for_ubuntu() {
  local id=io.github.dupadhyay3.twinframe-studio
  local stage=$out/stage home=usr/lib/twinframe-studio file depends
  mkdir -p "$stage"/{DEBIAN,usr/bin,usr/share/applications,usr/share/icons/hicolor/256x256/apps} \
    "$stage/$(dirname "$home")"
  cp -R build/obs/rundir/RelWithDebInfo "$stage/$home"
  find "$stage/$home" -name __pycache__ -prune -exec rm -r {} +
  ln -s "../lib/twinframe-studio/bin/twinframe-studio" "$stage/usr/bin/twinframe-studio"
  cp "packaging/$id.desktop" "$stage/usr/share/applications/"
  cp packaging/icon.png "$stage/usr/share/icons/hicolor/256x256/apps/$id.png"
  add_licences "$stage/usr/share/doc/twinframe-studio"
  mv "$stage/usr/share/doc/twinframe-studio/NOTICE.txt" \
    "$stage/usr/share/doc/twinframe-studio/copyright"

  # The files look for libraries in the build folder until now.
  local programs=()
  while IFS= read -r file; do
    if patchelf --print-rpath "$file" > /dev/null 2>&1; then
      programs+=("${file#"$stage/"}")
      strip --strip-debug "$file"
      patchelf --set-rpath \
        "\$ORIGIN:\$ORIGIN/$(realpath --relative-to="$(dirname "$file")" "$stage/$home/lib")" "$file"
    fi
  done < <(find "$stage/$home" -type f)

  mkdir -p "$stage/debian"
  echo "Source: twinframe-studio" > "$stage/debian/control"
  depends=$(cd "$stage" && dpkg-shlibdeps --ignore-missing-info -l"$home/lib" \
    -l"$home/lib/obs-modules/core" -O "${programs[@]}" 2> ../shlibdeps.log |
    sed -n 's/^shlibs:Depends=//p')
  rm -r "$stage/debian" "$out/shlibdeps.log"
  test -n "$depends"
  # QML files name these, so that search does not find them.
  for file in qtqml qtqml-models qtqml-workerscript qtquick qtquick-controls qtquick-layouts \
    qtquick-shapes qtquick-templates qtquick-window; do
    depends+=", qml6-module-$file"
  done
  # To check the other end of secure connections.
  depends+=", ca-certificates"
  cat > "$stage/DEBIAN/control" << CONTROL
Package: twinframe-studio
Version: $version
Architecture: $(dpkg --print-architecture)
Maintainer: $publisher <https://github.com/dupadhyay3/twinframe-studio>
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Depends: $depends
Recommends: gnome-keyring | kwalletmanager, pipewire, xdg-desktop-portal, xwayland
Suggests: v4l2loopback-dkms
Section: video
Priority: optional
Homepage: https://github.com/dupadhyay3/twinframe-studio
Description: stream and record in horizontal and vertical at once
 One scene has a horizontal and a vertical layout. Both can be streamed and
 recorded at the same time. TwinFrame Studio is built on libobs and can use
 plugins of OBS Studio.
CONTROL
  dpkg-deb --root-owner-group --build "$stage" \
    "$out/TwinFrame-Studio-$version-ubuntu-26.04-$(dpkg --print-architecture).deb"
  rm -r "$stage"
}

case "$(uname -s)" in
  MINGW* | MSYS*)
    # shellcheck source=scripts/windows-arch.sh
    source scripts/windows-arch.sh
    name=TwinFrame-Studio-$version-windows-$arch
    stage=$out/$name
    cp -R build/obs/rundir/RelWithDebInfo "$stage"
    find "$stage" -name '*.pdb' -delete
    add_licences "$stage/licences"
    scripts/sign-windows.sh "$stage/bin/64bit/"{twinframe-studio.exe,twinframe-bridge.dll}
    # The uninstaller can only be signed while the installer is made.
    sign=()
    if [[ -n "${TWINFRAME_SIGN_STORE:-}" ]]; then
      sign=("-DSIGN=\"$(cygpath -w "$BASH")\" scripts/sign-windows.sh")
    fi
    # Without this, Git Bash changes the options into paths.
    MSYS2_ARG_CONV_EXCL='*' makensis -V2 -NOCD "-DVERSION=$version" "-DARCH=$arch" \
      "-DPUBLISHER=$publisher" "${sign[@]}" \
      "-DSOURCE=$(cygpath -w "$PWD/$stage")" \
      "-DOUTPUT=$(cygpath -w "$PWD/$out/$name-setup.exe")" packaging/windows.nsi
    scripts/sign-windows.sh "$out/$name-setup.exe"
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
  Linux) package_for_ubuntu ;;
  *)
    echo "error: unsupported system $(uname -s)" >&2
    exit 1
    ;;
esac

ls -l "$out"
