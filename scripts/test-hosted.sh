#!/usr/bin/env bash
# Run one executable against an isolated Wayland server and session bus.
set -euo pipefail
unset DISPLAY WAYLAND_SOCKET
export WAYLAND_DISPLAY=cabochon-test
export GSETTINGS_BACKEND=memory
XDG_RUNTIME_DIR=$(mktemp -d /var/tmp/cabochon-wayland.XXXXXXXX)
export XDG_RUNTIME_DIR

finish() {
    if [[ -n ${server:-} ]]; then
        kill "$server" 2>/dev/null || true
        wait "$server" 2>/dev/null || true
    fi
    rm -rf --one-file-system -- "$XDG_RUNTIME_DIR"
}
trap "finish" EXIT
trap 'exit 130' INT TERM

# Allow AT-SPI activation without starting the desktop document portal,
# which can leave a FUSE mount racing cleanup after the bus exits.
mkdir "$XDG_RUNTIME_DIR/services"
ln -s /usr/share/dbus-1/services/org.a11y.Bus.service "$XDG_RUNTIME_DIR/services/"
cat >"$XDG_RUNTIME_DIR/bus.conf" <<EOF
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=$XDG_RUNTIME_DIR</listen>
  <auth>EXTERNAL</auth>
  <servicedir>$XDG_RUNTIME_DIR/services</servicedir>
  <policy context="default">
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF

weston --no-config --backend=headless-backend.so --shell=kiosk-shell.so \
    --width=1080 --height=640 --socket="$WAYLAND_DISPLAY" --idle-time=0 \
    --log="$XDG_RUNTIME_DIR/server.log" &
server=$!
for ((attempt=0; attempt<100; attempt++)); do
    if [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then
        timeout -k 3 45 dbus-run-session --config-file="$XDG_RUNTIME_DIR/bus.conf" -- "$@"
        trap - EXIT
        finish
        exit 0
    fi
    kill -0 "$server" 2>/dev/null || break
    sleep 0.05
done
cat "$XDG_RUNTIME_DIR/server.log" >&2
exit 1
