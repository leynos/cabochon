#!/usr/bin/env bash
# Called only inside the test's private Xvfb display.
set -euo pipefail
unset WAYLAND_DISPLAY WAYLAND_SOCKET
: "${XVFB_TEST_DISPLAY:?requires the private Xvfb test launcher}"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$PWD/no-session"
"$1" run --fonts bundled --locale en-GB --export-dir bundle &
application=$!
trap 'kill "$application" 2>/dev/null || true' EXIT
window=$(timeout 8 xdotool search --sync --all --onlyvisible --pid "$application" --name '^Hello, Cabochon$')
xdotool windowfocus --sync "$window" windowsize "$window" 1000 600
xdotool key shift+Tab a Tab
xdotool mousemove --window "$window" 20 15 click 1 mousemove 1100 710
xdotool key Return ctrl+q
wait "$application"
trap - EXIT
