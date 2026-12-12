#!/usr/bin/env bash
# Deliver a physical keyboard edit to the selected expression.
set -euo pipefail
unset WAYLAND_DISPLAY WAYLAND_SOCKET
: "${XVFB_TEST_DISPLAY:?requires a private Xvfb display}"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$PWD/no-session"
"$1" . formula-desktop "$2" < request &
application=$!
trap 'kill "$application" 2>/dev/null || true' EXIT
window=$(timeout 8 xdotool search --sync --all --onlyvisible --pid "$application" --name '^Formula$')
xdotool windowfocus --sync "$window"
xdotool key Tab End BackSpace 4 ctrl+s ctrl+q
wait "$application"
trap - EXIT
