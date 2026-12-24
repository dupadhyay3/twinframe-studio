#!/usr/bin/env bash
# Sends hundreds of random commands to the built app, quickly one after another, and
# fails if it crashes, hangs or reports an error of the interface. Everything that
# scripts/test-ui.sh clicked can be among them, so run that first. Not a part of
# GitHub Actions: each run is different, and a crash needs a person to look at it.
#
# Usage: scripts/stress-app.sh APP [COUNT]
# Ubuntu only: elsewhere it would change the stream keys of the person who runs it.
# The app's files stay in build/stress-app. Run it under gdb to see where it crashes.
set -euo pipefail

[[ $(uname -s) == Linux ]] || {
  echo "error: this would change your saved stream keys" >&2
  exit 1
}
app=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
count=${2:-700}
cd "$(dirname "${BASH_SOURCE[0]}")/.."
folder=$PWD/build/stress-app
rm -rf "$folder"
mkdir -p "$folder/profiles"

backend=$(dirname "$app")/ui/Backend.qml
trap 'cp ui/Backend.qml "$backend"' EXIT
python3 - "$count" build/test-ui/commands.txt ui/Backend.qml "$backend" << 'PYTHON'
import json
import random
import sys

count, commands, source, target = sys.argv[1:]
# These wait for the browser or a person.
skipped = {"signIn", "cancelSignIn", "foundRelease", "exportCollection", "setupDone"}
known = [json.loads(line) for line in open(commands, encoding="utf-8")]
known = [command for command in known if command["do"] not in skipped]
# The PipeWire sources of OBS need the bus that the app does not get below.
known = [command for command in known if "pipewire" not in (command.get("kind") or "")]
# What people do most, and what changes most.
often = [{"do": name} for name in
         ("undo", "redo", "copySelected", "startRecording", "stopRecording", "putOnAir")]
often += [
    {"do": "pasteItem", "separate": True},
    {"do": "pasteItem", "separate": False},
    {"do": "addSource", "kind": "color_source_v3", "label": "Colour", "link": True},
    {"do": "addScene", "name": "Scene"},
    {"do": "createVertical", "replace": True},
    {"do": "setStudio", "on": True},
    {"do": "setStudio", "on": False},
]
chosen = [random.choice(known if random.random() < 0.6 else often) for _ in range(int(count))]
# The numbers of the test are those of other scenes and sources, so most of them
# get one that exists.
sender = """    property var stress: %s
    property int turn: 0
    readonly property Timer clock: Timer {
        interval: 60
        repeat: true
        running: true
        onTriggered: {
            if (root.turn === root.stress.length) {
                console.log("STRESS DONE");
                stop();
                return;
            }
            const ids = {
                scene: root.scenes.map(scene => scene.id),
                item: root.items.map(item => item.id),
                source: root.mixer.map(sound => sound.source).concat(root.places.map(place => place.source ?? 0))
            };
            const command = root.stress[root.turn++];
            for (const name in ids) {
                if (name in command && ids[name].length > 0 && Math.random() < 0.8) {
                    command[name] = ids[name][Math.floor(Math.random() * ids[name].length)];
                }
            }
            console.log("STRESS", root.turn, JSON.stringify(command).slice(0, 300));
            root.command(JSON.stringify(command));
        }
    }

    signal command(""" % json.dumps(chosen)
text = open(source, encoding="utf-8").read()
assert text.count("    signal command(") == 1
with open(target, "w", encoding="utf-8") as file:
    file.write(text.replace("    signal command(", sender))
PYTHON

echo '{"format": 1, "data": {"setup_done": true}}' > "$folder/preferences.json"
# Without the bus, the app cannot reach the password store of the desktop.
DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent "$app" --settings-folder "$folder" > "$folder/output.txt" 2>&1 &
id=$!
for ((second = 0; second < count / 5 + 60; second++)); do
  if ! kill -0 "$id" 2> /dev/null || grep -q "STRESS DONE" "$folder/output.txt"; then
    break
  fi
  sleep 1
done
if ! grep -q "STRESS DONE" "$folder/output.txt"; then
  echo "error: the app ended or hangs after this:" >&2
  grep STRESS "$folder/output.txt" | tail -8 >&2
  # What is left belongs to this test.
  kill -9 "$id" 2> /dev/null || true
  exit 1
fi
kill "$id"
if grep -i "panicked\|\.qml:.*Error" "$folder/output.txt" >&2; then
  exit 1
fi
echo "The app did all $count commands."
