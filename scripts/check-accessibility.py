"""Exercise activation and actions through a private accessibility bus."""

import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib


def activate():
    """Request accessibility in the test session before opening a window."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    bus.call_sync(
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.freedesktop.DBus.Properties",
        "Set",
        GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))),
        None,
        Gio.DBusCallFlags.NONE,
        3000,
        None,
    )
    Atspi.init()


def descendants(node, depth=0):
    """Visit the small, known application tree in reading order."""
    if node is None or depth > 12:
        return
    yield node
    for index in range(node.get_child_count()):
        yield from descendants(node.get_child_at_index(index), depth + 1)


def find(app, role, name):
    """Drain desktop notifications until the required node appears."""
    deadline = time.monotonic() + 6
    stale = None
    context = GLib.MainContext.default()
    while app.poll() is None and time.monotonic() < deadline:
        while context.iteration(False):
            pass
        try:
            for node in descendants(Atspi.get_desktop(0)):
                if node.get_role() == role and node.get_name().startswith(name):
                    return node
        except GLib.Error as error:
            # Dismissing a dialog can retire nodes during the walk. Only
            # retry discovery. Repeating a successful action would be unsafe.
            stale = error
        time.sleep(0.05)
    raise RuntimeError(f"Missing accessible control {role} {name}") from stale


def exercise(binary):
    """Read actual labels and return via a menu action without script replay."""
    activate()
    command = [binary, "run", "--fonts", "bundled", "--locale", "en-GB"]
    with subprocess.Popen(command) as app:
        try:
            role = Atspi.Role
            find(app, role.LABEL, "Hello, Cabochon")
            find(app, role.ENTRY, "Greeting")
            for kind, name in (
                (role.PUSH_BUTTON, "About"),
                (role.PUSH_BUTTON, "OK"),
                (role.MENU, "File"),
                (role.MENU_ITEM, "Quit"),
            ):
                if not find(app, kind, name).do_action(0):
                    raise RuntimeError(f"Rejected action on {name}")
            if app.wait(timeout=5) != 0:
                raise RuntimeError("Application failed after Quit")
        finally:
            if app.poll() is None:
                app.kill()


if __name__ == "__main__":
    exercise(sys.argv[1])
