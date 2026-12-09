#!/bin/sh
# Export the real Patrol app's UI state (channels, queries, snapshot, timeline, layout) as the fixture JSON the
# spike UI reads through PATROL_SPIKE_FIXTURE. The output holds your own repositories and people: it defaults to a
# git-ignored path and must never be committed.
#
#   spike/tauri/scripts/export-fixture.sh [out.json]
#   PATROL_SPIKE_FIXTURE=spike/tauri/.private/patrol-fixture.json \
#     "spike/tauri/src-tauri/target/release/bundle/macos/Patrol Spike.app/Contents/MacOS/patrol-spike"
#
# Shape: the Data-valued "*.v1" keys are decoded from JSON to top-level keys; the plain layout keys go under
# "defaults". Other keys of the preferences domain (window frames, shortcut) are left out.
set -eu

root=$(cd "$(dirname "$0")/../../.." && pwd)
out=${1:-$root/spike/tauri/.private/patrol-fixture.json}
mkdir -p "$(dirname "$out")"
umask 077

defaults export com.tokibi.Patrol - | /usr/bin/python3 -I -c '
import json, plistlib, sys
prefs = plistlib.loads(sys.stdin.buffer.read())
blobs = ["channels.v1", "hosts.v1", "sections.v1", "snapshot.v1", "timeline.v1"]
layout = [
    "channels.v1.mutedSeeded", "collapsedNotificationHosts", "collapsedSections", "collapsedSidebarChannels",
    "displayMode", "notificationColumnWidth", "notificationGroupHeights", "notificationsPaneVisible",
    "popoverWidth", "rightPaneTab", "rightPaneVisible", "rightPaneWidth", "selectedChannelID", "sidebarWidth",
    "timelineColumnWidth", "timelinePaneVisible", "workColumnWidth",
]
fixture = {"defaults": {k: prefs[k] for k in layout if k in prefs}}
for k in blobs:
    if k in prefs:
        fixture[k] = json.loads(prefs[k])
json.dump(fixture, sys.stdout, ensure_ascii=False, indent=1)
' > "$out"
echo "wrote $out ($(wc -c < "$out" | tr -d ' ') bytes). Private: do not commit." >&2
