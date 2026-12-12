"""Exercise accessibility action and child failure diagnostics."""

import importlib.util
import subprocess
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.dont_write_bytecode = True

SCRIPT_PATH = Path(__file__).with_name("check-accessibility.py")
SCRIPT_SPEC = importlib.util.spec_from_file_location(
    "check_accessibility", SCRIPT_PATH
)
ACCESSIBILITY = importlib.util.module_from_spec(SCRIPT_SPEC)
SCRIPT_SPEC.loader.exec_module(ACCESSIBILITY)


class Roles:
    LABEL = "LABEL"
    ENTRY = "ENTRY"
    PUSH_BUTTON = "PUSH_BUTTON"
    MENU = "MENU"
    MENU_ITEM = "MENU_ITEM"


class FakeAtspi:
    Role = Roles


class FakeNode:
    def __init__(self, action):
        self.action = action

    def do_action(self, index):
        if isinstance(self.action, BaseException):
            raise self.action
        return self.action


class FakeChild:
    def __init__(self, wait_result=0, timeout=False, initial_status=None):
        self.wait_result = wait_result
        self.timeout = timeout
        self.status = initial_status
        self.wait_calls = []
        self.killed = False

    def poll(self):
        return self.status

    def wait(self, timeout):
        self.wait_calls.append(timeout)
        if self.timeout and timeout == 5:
            raise subprocess.TimeoutExpired("fake-child", timeout)
        if self.killed:
            self.status = -9
        else:
            self.status = self.wait_result
        return self.status

    def kill(self):
        self.killed = True


class AccessibilityDiagnosticsTests(unittest.TestCase):
    def run_exercise(self, child, actions=None):
        actions = actions or {}
        invoked = []

        def find(_app, role, name):
            if name in ("Hello, Cabochon", "Greeting"):
                return FakeNode(True)
            invoked.append((role, name))
            action = actions.get(name, True)
            return FakeNode(action)

        with (
            patch.object(ACCESSIBILITY, "activate"),
            patch.object(
                ACCESSIBILITY,
                "accessibility_modules",
                return_value=(FakeAtspi, None, None),
            ),
            patch.object(ACCESSIBILITY, "find", side_effect=find),
            patch.object(ACCESSIBILITY.subprocess, "Popen", return_value=child),
        ):
            self.invoked = invoked
            ACCESSIBILITY.exercise("fake-cabochon")
        return invoked

    def test_all_actions_succeed(self):
        child = FakeChild()

        invoked = self.run_exercise(child)

        self.assertEqual(
            invoked,
            [
                (Roles.PUSH_BUTTON, "About"),
                (Roles.PUSH_BUTTON, "OK"),
                (Roles.MENU, "File"),
                (Roles.MENU_ITEM, "Quit"),
            ],
        )
        self.assertFalse(child.killed)
        self.assertEqual(child.wait_calls, [5])

    def test_rejected_action_names_role_and_does_not_retry(self):
        child = FakeChild()

        with self.assertRaisesRegex(
            RuntimeError, "AT-SPI action PUSH_BUTTON 'About' was rejected"
        ) as raised:
            self.run_exercise(child, {"About": False})

        self.assertEqual(
            str(raised.exception),
            "AT-SPI action PUSH_BUTTON 'About' was rejected; "
            "child status before cleanup: still running",
        )
        self.assertEqual(len(self.invoked), 1)
        self.assertEqual(child.wait_calls, [2])
        self.assertTrue(child.killed)

    def test_disconnects_preserve_action_and_child_state(self):
        cases = (
            {
                "action": "About",
                "role": Roles.PUSH_BUTTON,
                "initial_status": None,
                "status_text": "still running",
                "action_count": 1,
                "killed": True,
                "wait_calls": [2],
            },
            {
                "action": "Quit",
                "role": Roles.MENU_ITEM,
                "initial_status": 0,
                "status_text": "exited with status 0",
                "action_count": 4,
                "killed": False,
                "wait_calls": [],
            },
        )
        for case in cases:
            with self.subTest(action=case["action"]):
                child = FakeChild(initial_status=case["initial_status"])
                disconnect = OSError("peer disconnected")
                with self.assertRaises(RuntimeError) as raised:
                    self.run_exercise(child, {case["action"]: disconnect})

                self.assertIn(
                    f"AT-SPI action {case['role']} '{case['action']}' raised OSError",
                    str(raised.exception),
                )
                self.assertEqual(raised.exception.__cause__.__cause__, disconnect)
                self.assertIn(
                    f"child status before cleanup: {case['status_text']}",
                    str(raised.exception),
                )
                self.assertEqual(len(self.invoked), case["action_count"])
                self.assertEqual(child.killed, case["killed"])
                self.assertEqual(child.wait_calls, case["wait_calls"])

    def test_event_drain_stops_at_lookup_deadline(self):
        class PendingContext:
            def __init__(self):
                self.iterations = 0

            def iteration(self, may_block):
                self.iterations += 1
                return True

        context = PendingContext()
        instants = iter((0.0, 0.5, 1.1))
        with patch.object(
            ACCESSIBILITY.time, "monotonic", side_effect=instants.__next__
        ):
            ACCESSIBILITY.drain_events(context, deadline=1.0)

        self.assertEqual(context.iterations, 2)

    def test_timeout_reports_running_child_before_cleanup(self):
        child = FakeChild(timeout=True)

        with self.assertRaisesRegex(
            RuntimeError,
            "did not exit after Quit.*child status before cleanup: still running",
        ) as raised:
            self.run_exercise(child)

        self.assertIsInstance(raised.exception.__cause__, RuntimeError)
        self.assertEqual(child.wait_calls, [5, 2])
        self.assertTrue(child.killed)

    def test_nonzero_exit_is_reported_without_cleanup(self):
        child = FakeChild(wait_result=17)

        with self.assertRaisesRegex(
            RuntimeError, "application exited with status 17 after Quit"
        ) as raised:
            self.run_exercise(child)

        self.assertIn(
            "child status before cleanup: exited with status 17",
            str(raised.exception),
        )
        self.assertFalse(child.killed)

    def test_interrupt_still_cleans_up_child(self):
        child = FakeChild()

        with self.assertRaises(KeyboardInterrupt):
            self.run_exercise(child, {"About": KeyboardInterrupt()})

        self.assertTrue(child.killed)
        self.assertEqual(child.wait_calls, [2])


if __name__ == "__main__":
    unittest.main()
