#!/usr/bin/env bash
# Exercise a real interactive session on the private test display.
set -euo pipefail
unset WAYLAND_DISPLAY WAYLAND_SOCKET
: "${XVFB_TEST_DISPLAY:?requires a private Xvfb display}"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$PWD/no-session"
"$1" --project . open &
application=$!
trap 'kill "$application" 2>/dev/null || true' EXIT
window=$(timeout 8 xdotool search --sync --all --onlyvisible --pid "$application" --name '^Currency document$')
xdotool windowfocus --sync "$window"
xdotool key ctrl+n ctrl+e ctrl+i ctrl+q
wait "$application"
trap - EXIT
