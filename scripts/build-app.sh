#!/usr/bin/env bash
# Builds the app and its Qt bridge, and places them with the OBS modules so
# that the app can run. Run scripts/build-obs.sh first.
#
# Set QT_DIR to a Qt 6.11.1 folder that includes Qt Quick, for example
# C:/Qt/6.11.1/msvc2022_64, C:/Qt/6.11.1/msvc2022_arm64 or ~/Qt/6.11.1/macos. The Qt that OBS downloads
# cannot be used: it does not include Qt Quick.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
config=RelWithDebInfo
rundir=build/obs/rundir/$config

cmake_args=(-S bridge -B build/bridge -DCMAKE_BUILD_TYPE="$config")
if [[ -n "${QT_DIR:-}" ]]; then
  cmake_args+=(-DCMAKE_PREFIX_PATH="$QT_DIR")
elif [[ "$(uname -s)" != Linux ]]; then
  echo "error: set QT_DIR to a Qt 6.11.1 folder that includes Qt Quick" >&2
  exit 1
fi
if [[ "$(uname -s)" != MINGW* && "$(uname -s)" != MSYS* ]]; then
  cmake_args+=(-G Ninja)
fi

cmake "${cmake_args[@]}"
cmake --build build/bridge --config $config --parallel
cargo build --release --locked -p twinframe-studio

case "$(uname -s)" in
  Linux)
    cp target/release/twinframe-studio "$rundir/bin/"
    cp build/bridge/libtwinframe-bridge.so "$rundir/lib/"
    ui=$rundir/bin/ui
    app=$rundir/bin/twinframe-studio
    test_dock=build/bridge/test-dock.so
    ;;
  MINGW* | MSYS*)
    bin=$rundir/bin/64bit
    cp target/release/twinframe-studio.exe build/bridge/$config/twinframe-bridge.dll "$bin/"
    "$QT_DIR/bin/windeployqt.exe" --release --qmldir ui "$bin/twinframe-bridge.dll"
    ui=$bin/ui
    app=$bin/twinframe-studio.exe
    test_dock=build/bridge/$config/test-dock.dll
    ;;
  Darwin)
    contents="build/TwinFrame Studio.app/Contents"
    rm -rf "build/TwinFrame Studio.app"
    mkdir -p "$contents"/{MacOS,Frameworks,PlugIns}
    version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
    cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>twinframe-studio</string>
  <key>CFBundleIdentifier</key><string>io.github.dupadhyay3.twinframe-studio</string>
  <key>CFBundleName</key><string>TwinFrame Studio</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>NSHumanReadableCopyright</key><string>Published by $(< packaging/publisher.txt). GPL-2.0-or-later.</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>LSMinimumSystemVersion</key><string>26.0</string>
  <key>LSAppNapIsDisabled</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSCameraReactionEffectGesturesEnabledDefault</key><false/>
  <key>NSCameraUsageDescription</key><string>Shows your camera in your scenes.</string>
  <key>NSMicrophoneUsageDescription</key><string>Adds your microphone to your stream.</string>
  <key>NSLocalNetworkUsageDescription</key><string>Reaches streaming servers, cameras and remote controls in your network.</string>
  <key>NSBluetoothAlwaysUsageDescription</key><string>A web page in the app asks for Bluetooth. The app itself does not need it.</string>
</dict>
</plist>
PLIST
    mkdir -p "$contents/Resources"
    cp packaging/icon.icns "$contents/Resources/"
    cp target/release/twinframe-studio "$contents/MacOS/"
    cp build/bridge/libtwinframe-bridge.dylib "$contents/Frameworks/"
    cp -R build/obs/libobs/$config/libobs.framework "$contents/Frameworks/"
    cp -R build/obs/libobs-opengl/$config/*.dylib build/obs/frontend/api/$config/*.dylib "$contents/Frameworks/"
    cp -R vendor/obs-studio/.deps/obs-deps-[0-9]*/lib/*.dylib "$contents/Frameworks/"
    find vendor/obs-studio/.deps/obs-deps-[0-9]* -name Syphon.framework -prune \
      -exec cp -R {} "$contents/Frameworks/" \;
    test -d "$contents/Frameworks/Syphon.framework"
    find build/obs/plugins -path "*/$config/*.plugin" -prune -exec cp -R {} "$contents/PlugIns/" \;
    # Lua and Python scripts look for these here.
    find build/obs/shared/obs-scripting -path "*/$config/*" \
      \( -name '*obslua.so' -o -name '*obspython.so' \) -exec cp {} "$contents/PlugIns/" \;
    find build/obs/shared/obs-scripting -path "*/$config/*" \
      -name 'obs-scripting.dylib' -exec cp {} "$contents/Frameworks/" \;
    find build/obs/shared/obs-scripting -path "*/$config/*" -name obspython.py \
      -exec cp {} "$contents/Resources/" \;
    test -f "$contents/PlugIns/obslua.so"
    test -f "$contents/PlugIns/_obspython.so"
    test -f "$contents/Resources/obspython.py"
    "$QT_DIR/bin/macdeployqt" "build/TwinFrame Studio.app" -qmldir=ui
    # After macdeployqt, which does not know Chromium.
    cp -R vendor/obs-studio/.deps/cef_binary_*/Release/"Chromium Embedded Framework.framework" \
      "$contents/Frameworks/"
    # Chromium looks for helpers with the name of the app's program.
    for variant in ":" " (GPU):.gpu" " (Plugin):.plugin" " (Renderer):.renderer"; do
      old="OBS Helper${variant%%:*}"
      new="twinframe-studio Helper${variant%%:*}"
      helper="$contents/Frameworks/$new.app"
      cp -R "build/obs/plugins/obs-browser/$config/$old.app" "$helper"
      mv "$helper/Contents/MacOS/$old" "$helper/Contents/MacOS/$new"
      for key in CFBundleExecutable CFBundleName CFBundleDisplayName; do
        plutil -replace "$key" -string "$new" "$helper/Contents/Info.plist"
      done
      plutil -replace CFBundleIdentifier \
        -string "io.github.dupadhyay3.twinframe-studio.helper${variant#*:}" \
        "$helper/Contents/Info.plist"
    done
    codesign --force --deep --sign - "build/TwinFrame Studio.app"
    ui=$contents/MacOS/ui
    app=$contents/MacOS/twinframe-studio
    test_dock=build/bridge/test-dock.so
    ;;
esac
mkdir -p "$ui"
cp ui/qmldir ui/*.qml "$ui/"
# Plugins use texts of OBS itself, such as "Browse".
cp vendor/obs-studio/frontend/data/locale/en-US.ini "$ui/obs-texts.ini"

echo
echo "Built. To run it with the test plugin:"
echo "  \"$app\" --plugin $test_dock"
