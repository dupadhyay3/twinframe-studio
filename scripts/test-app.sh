#!/usr/bin/env bash
# Starts the built app with a red source, records both layouts, and checks the
# window and the files. A blue web page covers the right half, and a green one is
# in a dock. Nothing may cover the window. A Lua script has to see each scene.
#
# Usage: scripts/test-app.sh APP [PLUGIN]
# FFMPEG is the FFmpeg program to use. CLOSINGS is how often to close the app soon
# after its start. The app's files stay in build/test-app.
set -euo pipefail

app=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
arguments=()
if [[ $# -gt 1 ]]; then
  arguments=(--plugin "$(cd "$(dirname "$2")" && pwd)/$(basename "$2")")
fi
cd "$(dirname "${BASH_SOURCE[0]}")/.."
folder=$PWD/build/test-app
rm -rf "$folder"
mkdir -p "$folder/collections"

# Each scene collection has its own scripts.
cat > "$folder/test.lua" << 'LUA'
obs = obslua
function script_load(settings)
  obs.obs_frontend_add_event_callback(function(event)
    if event == obs.OBS_FRONTEND_EVENT_SCENE_CHANGED then
      local scene = obs.obs_frontend_get_current_scene()
      print("scene: " .. obs.obs_source_get_name(scene))
      obs.obs_source_release(scene)
    end
  end)
end
LUA
script=$folder/test.lua
if [[ $(uname -s) == MINGW* ]]; then
  script=$(cygpath -m "$script")
fi
# The red box is larger than the canvas, because the picture keeps its shape.
cat > "$folder/collections/Default.json" << JSON
{"format": 1, "data": {
  "scenes": [{"id": 5, "name": "Scene 1",
    "horizontal": {"items": [
      {"id": 10, "source": 1, "visible": true, "locked": false,
        "rect": {"x": 0, "y": -420, "width": 1920, "height": 1920}},
      {"id": 11, "source": 2, "visible": true, "locked": false,
        "rect": {"x": 960, "y": 0, "width": 960, "height": 1080}}]},
    "vertical": {"items": [
      {"id": 12, "source": 1, "visible": true, "locked": false,
        "rect": {"x": -420, "y": 0, "width": 1920, "height": 1920}}]}}],
  "sources": {
    "1": {"name": "Red", "kind": "color_source_v3", "settings": {
      "color": 4278190335, "width": 100, "height": 100}},
    "2": {"name": "Page", "kind": "browser_source", "settings": {
      "url": "data:text/html,<body style='background:rgb(0,0,255)' onclick='this.style.background=\`rgb(255,255,0)\`'>",
      "width": 960, "height": 1080}}},
  "plugin_data": {"scripts-tool": [{"path": "$script", "settings": {}}]},
  "current": 5, "next_id": 20}}
JSON

# The green page is in a dock.
cat > "$folder/preferences.json" << 'JSON'
{"format": 1, "data": {"setup_done": true, "last_page_id": 1, "pages": [
  {"id": 1, "name": "Green page",
    "address": "data:text/html,<body style='background:rgb(0,200,0)'>"}]}}
JSON

# GitHub Actions has no graphics card. Some Macs draw less than one frame a second at
# full size, and Windows on ARM loses most frames. Windows on x64 can do it.
if [[ $(uname -s) == MINGW* ]]; then
  # shellcheck source=scripts/windows-arch.sh
  source scripts/windows-arch.sh
fi
if [[ ${arch:-} != x64 ]]; then
  mkdir "$folder/profiles"
  cat > "$folder/profiles/Default.json" << 'JSON'
{"format": 1, "data": {"fps": 30,
  "horizontal": {"quality": 480}, "vertical": {"quality": 480}}}
JSON
fi

# A build for Linux can be without Chromium.
has_pages=yes
if [[ $(uname -s) == Linux && ! -f $(dirname "$app")/../lib/obs-modules/core/obs-browser.so ]]; then
  has_pages=
fi

ffmpeg=${FFMPEG:-ffmpeg}
take_picture() { # FILE
  case $(uname -s) in
    Linux) "$ffmpeg" -y -v error -f x11grab -i "$DISPLAY" -frames:v 1 "$1" ;;
    Darwin) screencapture -x "$1" ;;
    *) "$ffmpeg" -y -v error -f gdigrab -i desktop -frames:v 1 "$1" ;;
  esac
}
# What keeps the computer from sleeping now.
list_wakers() {
  case $(uname -s) in
    Linux) ;;
    Darwin) pmset -g assertions ;;
    *) MSYS2_ARG_CONV_EXCL='*' powercfg /requests ;;
  esac > "$folder/wakers.txt"
}
# Counts the points of a picture that have about the colour of the buttons, of the
# red source and of the web page.
count() { # FILE
  "$ffmpeg" -v error -i "$1" -vf scale=640:-2:flags=neighbor -f rawvideo \
    -pix_fmt rgb24 - | od -An -v -tu1 | tr ' ' '\n' | grep . |
    awk '
      function near(a, b) { return a - b < 40 && b - a < 40 }
      function is(r, g, b) { return near(part[1], r) && near(part[2], g) && near(part[0], b) }
      { part[NR % 3] = $1 }
      NR % 3 == 0 { buttons += is(108, 99, 255); red += is(255, 0, 0); page += is(0, 200, 0) }
      END { print buttons + 0, red + 0, page + 0 }'
}
# Pictures until the app has closed, because a computer without a graphics card
# draws the window late, above all a web page. They are looked at later: that
# takes longer.
watch_window() {
  sleep 7
  for number in {01..20}; do
    [[ ! -e $folder/closed ]] || break
    take_picture "$folder/window-$number.png"
    sleep 1
  done
}
# The first use of FFmpeg takes many seconds on Windows on ARM, which translates it.
take_picture "$folder/window-0.png"
count "$folder/window-0.png" > /dev/null
rm "$folder/window-0.png"
watch_window &
camera=$!
(sleep 9 && list_wakers) &
wakers=$!

# Adds an empty scene after half of the time, and shows it.
"$app" --settings-folder "$folder" --smoke-test 24000 --record \
  ${arguments[@]+"${arguments[@]}"} || {
  code=$?
  echo "error: the app ended with code $code" >&2
  # Windows does not say which library is missing.
  if [[ $(uname -s) == MINGW* ]]; then
    ldd "$app" | grep -vi ' => /c/windows/' >&2 || true
  fi
  exit 1
}

touch "$folder/closed"

# OBS has no scripts on Windows on ARM.
if [[ $(uname -s) != MINGW* || -e $(dirname "$app")/obs-scripting.dll ]]; then
  for scene in "Scene 1" Test; do
    grep -q "test.lua\] scene: $scene" "$folder"/logs/* || {
      echo "error: the script did not see the scene $scene" >&2
      exit 1
    }
  done
  echo "The script runs."
fi

if [[ $# -gt 1 ]]; then
  grep -q "canvases of plugins: yes" "$folder"/logs/* || {
    echo "error: a plugin cannot have its own canvas" >&2
    exit 1
  }
fi

# The plugin starts the virtual camera. There is none on macOS.
if [[ $# -gt 1 && $(uname -s) != Darwin ]]; then
  for event in started stopped; do
    grep -q "camera $event" "$folder"/logs/* || {
      echo "error: the virtual camera has not $event" >&2
      exit 1
    }
  done
  echo "The virtual camera started and stopped."
fi

wait "$camera" "$wakers"
if [[ $(uname -s) != Linux ]] && ! grep -qi twinframe "$folder/wakers.txt"; then
  echo "error: the computer can sleep during a recording" >&2
  cat "$folder/wakers.txt" >&2
  exit 1
fi

buttons=0 preview=0 page=0 best=0
for picture in "$folder"/window-*.png; do
  read -r some_buttons some_preview some_page < <(count "$picture")
  buttons=$((some_buttons > buttons ? some_buttons : buttons))
  preview=$((some_preview > preview ? some_preview : preview))
  page=$((some_page > page ? some_page : page))
  if ((some_preview + some_page >= best)); then
    best=$((some_preview + some_page))
    cp "$picture" "$folder/window.png"
  fi
done
echo "The window: $buttons points of buttons, $preview points of the red source, $page points of the web page"
if ((buttons < 300 || preview < 3000)); then
  echo "error: the window is not drawn" >&2
  exit 1
fi

if [[ -n $has_pages ]] && ((page < 1000)); then
  echo "error: the web page in the dock is not drawn" >&2
  exit 1
fi

# Checks the colour of a part of the picture at a time.
check() { # FILE SECONDS CROP RED GREEN BLUE
  local colour wanted=("${@:4}") index
  read -ra colour < <("$ffmpeg" -v error -ss "$2" -i "$1" -frames:v 1 \
    -vf "crop=$3,scale=1:1:flags=area" -f rawvideo -pix_fmt rgb24 - |
    od -An -tu1)
  echo "$(basename "$1"), $2 s, $3: ${colour[*]:-no picture}, wanted ${wanted[*]}"
  for index in 0 1 2; do
    local difference=$((${colour[index]:?no picture} - wanted[index]))
    if ((${difference#-} > 16)); then
      echo "error: wrong colour" >&2
      return 1
    fi
  done
}

ls -l "$folder/recordings"
# The scene changes after 12 s. A computer without a graphics card needs most of
# that time to load the web page.
horizontal=("$folder"/recordings/*Horizontal.mp4)
vertical=("$folder"/recordings/*Vertical.mp4)
check "${horizontal[0]}" 11 "iw*0.25:ih:0:0" 255 0 0
check "${horizontal[0]}" 11 "iw*0.25:ih:iw*0.75:0" 0 0 255
check "${vertical[0]}" 11 "iw:ih:0:0" 255 0 0
# Late, because at two frames a second the change reaches the file seconds later.
for file in "${horizontal[0]}" "${vertical[0]}"; do
  check "$file" 22 "iw:ih:0:0" 0 0 0
done
echo "The recordings are right."

# The plugin takes one of the layout, and one of the web page after a click.
if [[ $# -gt 1 ]]; then
  layout=("$folder"/recordings/*Horizontal.png)
  page=("$folder"/recordings/*Page.png)
  check "${layout[0]}" 0 "iw*0.25:ih:0:0" 255 0 0
  check "${page[0]}" 0 "iw:ih:0:0" 255 255 0
  echo "The screenshots are right."
fi

# A crash must be in a report, and the next start must say so.
if [[ $# -gt 1 ]]; then
  if TEST_DOCK_CRASH=1 "$app" --settings-folder "$folder" --smoke-test 3000 \
    "${arguments[@]}"; then
    echo "error: the plugin did not crash the app" >&2
    exit 1
  fi
  if [[ $(uname -s) == MINGW* ]]; then
    grep -q test-dock "$folder"/logs/*_crash.txt
  fi
  # Closing must also work while web pages and plugins still start.
  times=(3000 500 1500 3000 1000 2000)
  for ((number = 0; number < ${CLOSINGS:-4}; number++)); do
    time=${times[number % ${#times[@]}]}
    "$app" --settings-folder "$folder" --smoke-test "$time" --record \
      "${arguments[@]}" || {
      echo "error: closing $number, after $time ms, ended with code $?" >&2
      exit 1
    }
    # The app only keeps its newest logs.
    if ((number == 0)) && ! grep -q "did not close properly" "$folder"/logs/*; then
      echo "error: the app did not notice the crash" >&2
      exit 1
    fi
  done
  echo "The app noticed the crash."
fi
