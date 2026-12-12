"""Exercise activation and actions through a private accessibility bus."""

import subprocess
import sys
import time
from functools import cache


@cache
def accessibility_modules():
    """Load AT-SPI bindings once, after the test module can be imported."""
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, Gio, GLib

    return Atspi, Gio, GLib


def activate():
    """Request accessibility in the test session before opening a window."""
    atspi, gio, glib = accessibility_modules()
    bus = gio.bus_get_sync(gio.BusType.SESSION, None)
    bus.call_sync(
        "org.a11y.Bus",
        "/org/a11y/bus",
        "org.freedesktop.DBus.Properties",
        "Set",
        glib.Variant(
            "(ssv)", ("org.a11y.Status", "IsEnabled", glib.Variant("b", True))
        ),
        None,
        gio.DBusCallFlags.NONE,
        3000,
        None,
    )
    atspi.init()


def descendants(node, depth=0):
    """Visit the small, known application tree in reading order."""
    if node is None or depth > 12:
        return
    yield node
    for index in range(node.get_child_count()):
        yield from descendants(node.get_child_at_index(index), depth + 1)


def find_control(desktop, role, name):
    """Search the accessible tree once for the requested role and name.

    For example, `find_control(tree, Role.MENU, "File")` returns the
    matching menu node or `None`.
    """
    return next(
        (
            node
            for node in descendants(desktop)
            if node.get_role() == role and node.get_name().startswith(name)
        ),
        None,
    )


def drain_events(context, deadline):
    """Drain pending GLib events while time remains in the lookup deadline."""
    while time.monotonic() < deadline and context.iteration(False):
        pass


def find(app, role, name):
    """Wait for one matching node, retrying only transient tree lookup errors.

    For example, a stale node is rediscovered after queued desktop events run.
    """
    atspi, _, glib = accessibility_modules()
    deadline = time.monotonic() + 6
    context = glib.MainContext.default()
    stale = None
    while app.poll() is None and time.monotonic() < deadline:
        drain_events(context, deadline)
        if time.monotonic() >= deadline:
            break
        try:
            node = find_control(atspi.get_desktop(0), role, name)
            if node is not None:
                return node
        except glib.Error as error:
            # Tree nodes can retire while dialogs close. Actions stay single-shot.
            stale = error
        time.sleep(min(0.05, max(0, deadline - time.monotonic())))
    raise RuntimeError(f"Missing accessible control {role} {name}") from stale


def invoke_action(app, role, role_name, name):
    """Invoke one named action once and retain its transport failure.

    For example, a failed File menu request names both `MENU` and `File`.
    """
    try:
        accepted = find(app, role, name).do_action(0)
    except Exception as error:
        raise RuntimeError(
            f"AT-SPI action {role_name} {name!r} raised "
            f"{type(error).__name__}: {error}"
        ) from error
    if not accepted:
        raise RuntimeError(f"AT-SPI action {role_name} {name!r} was rejected")


def status_description(status):
    """Describe the child state captured before cleanup begins.

    For example, `status_description(None)` returns `"still running"`.
    """
    return "still running" if status is None else f"exited with status {status}"


def perform_desktop_actions(app):
    """Run the four fixed actions once, then require a clean child exit.

    For example, a rejected `MENU` action raises before Quit is dispatched.
    """
    role = accessibility_modules()[0].Role
    find(app, role.LABEL, "Hello, Cabochon")
    find(app, role.ENTRY, "Greeting")
    actions = (
        (role.PUSH_BUTTON, "PUSH_BUTTON", "About"),
        (role.PUSH_BUTTON, "PUSH_BUTTON", "OK"),
        (role.MENU, "MENU", "File"),
        (role.MENU_ITEM, "MENU_ITEM", "Quit"),
    )
    for kind, role_name, name in actions:
        invoke_action(app, kind, role_name, name)
    try:
        status = app.wait(timeout=5)
    except subprocess.TimeoutExpired as error:
        raise RuntimeError("application did not exit after Quit") from error
    if status != 0:
        raise RuntimeError(f"application exited with status {status} after Quit")


def cleanup_child(app):
    """Kill a running child with a bounded wait, preserving its prior state."""
    status_before_cleanup = app.poll()
    cleanup_failure = None
    if status_before_cleanup is None:
        try:
            app.kill()
        except ProcessLookupError:
            pass
        except Exception as error:
            cleanup_failure = error
        try:
            app.wait(timeout=2)
        except Exception as error:
            cleanup_failure = error
    return status_before_cleanup, cleanup_failure


def exercise(binary):
    """Read actual labels and return via a menu action without script replay."""
    activate()
    command = [binary, "run", "--fonts", "bundled", "--locale", "en-GB"]
    app = subprocess.Popen(command)
    failure = None
    try:
        perform_desktop_actions(app)
    except Exception as error:
        failure = error
    finally:
        status_before_cleanup, cleanup_failure = cleanup_child(app)

    if failure is not None:
        diagnostic = (
            f"{failure}; child status before cleanup: "
            f"{status_description(status_before_cleanup)}"
        )
        if cleanup_failure is not None:
            diagnostic += (
                "; cleanup failed within the 2-second bound: "
                f"{type(cleanup_failure).__name__}: {cleanup_failure}"
            )
        raise RuntimeError(diagnostic) from failure
    if cleanup_failure is not None:
        raise RuntimeError(
            "child cleanup failed within the 2-second bound: "
            f"{type(cleanup_failure).__name__}: {cleanup_failure}; "
            "(child status before cleanup: "
            f"{status_description(status_before_cleanup)})"
        ) from cleanup_failure


if __name__ == "__main__":
    exercise(sys.argv[1])
