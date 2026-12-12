#!/usr/bin/env bash
# Exercise inspector activation and shutdown on a private X display.
set -euo pipefail
unset WAYLAND_DISPLAY WAYLAND_SOCKET
: "${XVFB_TEST_DISPLAY:?requires a private Xvfb display}"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$PWD/no-session"
"$1" . desktop < request &
application=$!
trap 'kill "$application" 2>/dev/null || true' EXIT
window=$(timeout 8 xdotool search --sync --all --onlyvisible --pid "$application" --name '^Knowledge workspace$')
xdotool windowfocus --sync "$window"
xdotool key ctrl+i ctrl+q
wait "$application"
trap - EXIT
