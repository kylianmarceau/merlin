"""CPU, energy and footprint while scrolling the real 480-tab strip and sidebar.

The harness supplies one pointer event per poll (about 20 per second).
Check that each sweep brings the requested end into view and the other
one leaves it. This measures the cost of the same scroll input in both
builds. It does not measure the display's maximum frame rate.
"""
from __future__ import annotations

import contextlib
import tempfile
import time
from pathlib import Path

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report
from probe_runtime import Measurements


class Scroll(Measurements):
    def pointer(self, command):
        result = self.pointer_file.with_suffix(".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        wait_until(result.exists, interval=.004, message=f"the window to answer {command!r}")
        return result.read_text()

    def find(self, label):
        value = self.pointer(f"find {label}")
        return value if value != "none" else None

    def test_horizontal(self):
        self.sweeps("strip")

    def test_vertical(self):
        self.sweeps("sidebar")

    def sweeps(self, layout):
        sidebar = layout == "sidebar"
        with contextlib.ExitStack() as stack:
            self.pointer_file = Path(stack.enter_context(tempfile.TemporaryDirectory())) / "pointer"
            self.server = stack.enter_context(contextlib.closing(PageServer()))
            self.m = stack.enter_context(contextlib.closing(Merlin(
                self.server, **self.local_profile, implicit_start=True, throttle_inactive=True,
                extra_env={"MERLIN_E2E_POINTER": str(self.pointer_file)})))
            self.m.command("vertical-tabs on" if sidebar else "vertical-tabs off")
            expected = "sidebar" if sidebar else "top"
            wait_until(lambda: self.m.snapshot()["modal"].get("tabLayout") == expected, message=f"{layout} layout")
            count = 480
            self.m.open("/icon-page?name=Begin", host="first.test")
            for _ in range(count - 1):
                self.ok(self.m.shell_call("tabs.create"))
            self.m.open("/icon-page?name=Finish", host="last.test")
            tabs = self.m.snapshot()["tabs"]
            self.assertEqual(len(tabs), count)

            def titles_ready():
                rows = self.m.snapshot()["tabs"]
                return [rows[0]["title"], rows[-1]["title"]] == ["Begin", "Finish"]

            wait_until(titles_ready, message="titles in the first and last tabs")

            # The active tab stays in the accessibility tree offscreen.
            # Hit-test actual window coordinates to distinguish it.
            def visible(label):
                frame = self.find(label)
                if frame is None:
                    return False
                x, y, w, h = map(float, frame.split())
                if x < 0 or y < 0:
                    return False
                return self.pointer(f"probe {x + 12} {y + h / 2}") == f"label:{label}"

            wait_until(lambda: visible("Finish"), message="last marker")
            self.ok(self.m.shell_call("tabs.activate", {"tabId": tabs[0]["id"]}))
            wait_until(lambda: self.m.snapshot()["activeTabId"] == tabs[0]["id"], message="first tab active")
            wait_until(lambda: visible("Begin"), message="first marker")
            start = self.find("Begin")
            x, y, w, h = map(float, start.split())
            at = f"{x + w / 2} {y + h / 2}"
            time.sleep(1)
            report(stage=f"{layout}-scroll-ready", n=count, **self.memory(2))
            directions = [(-1, "Finish", "Begin"), (1, "Begin", "Finish")] * 2
            steps = 38
            before = self.sample()
            for sign, target, hidden in directions:
                for _ in range(steps):
                    self.pointer(f"scroll {at} {sign * 740 if sidebar else 0} {0 if sidebar else sign * 1250}")
                wait_until(lambda: visible(target), timeout=3, message=f"{target} at end of sweep")
                self.assertFalse(visible(hidden))
            self.resources(f"{layout}-scroll-work", before, self.sample())
            self.assertEqual([t["id"] for t in self.m.snapshot()["tabs"]], [t["id"] for t in tabs])
            self.assertEqual(str(self.m.active_tab()["id"]), str(tabs[0]["id"]))
            report(stage=f"{layout}-scroll-done", n=count, events=len(directions) * steps, **self.memory(2))
