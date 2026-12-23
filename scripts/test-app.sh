#!/usr/bin/env bash
# Starts the built app with a red source, records both layouts, and checks the
# files. On Windows and macOS a blue web page covers the right half.
#
# Usage: scripts/test-app.sh APP [PLUGIN]
# FFMPEG is the FFmpeg program to use. The app's files stay in build/test-app.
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

if [[ $(uname -s) == Linux ]]; then
  right="255 0 0" # Without a browser module.
else
  right="0 0 255"
fi
# The red box is larger than the canvas, because the picture keeps its shape.
cat > "$folder/collections/Default.json" << 'JSON'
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
      "url": "data:text/html,<body style='background:rgb(0,0,255)'>",
      "width": 960, "height": 1080}}},
  "current": 5, "next_id": 20}}
JSON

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

ffmpeg=${FFMPEG:-ffmpeg}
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
horizontal=("$folder"/recordings/*Horizontal.mp4)
vertical=("$folder"/recordings/*Vertical.mp4)
check "${horizontal[0]}" 8 "iw*0.25:ih:0:0" 255 0 0
# shellcheck disable=SC2086 # Three numbers.
check "${horizontal[0]}" 8 "iw*0.25:ih:iw*0.75:0" $right
check "${vertical[0]}" 8 "iw:ih:0:0" 255 0 0
for file in "${horizontal[0]}" "${vertical[0]}"; do
  check "$file" 18 "iw:ih:0:0" 0 0 0
done
echo "The recordings are right."
