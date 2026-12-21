"""Scroll 480 Start tabs or a sidebar of 96 pages with distinct icons.

The harness supplies one pointer event per poll (about 20 per second).
Check that each sweep brings the requested end into view and the other
one leaves it. This measures the cost of the same scroll input in both
builds. It does not measure the display's maximum frame rate.
"""
from __future__ import annotations

import contextlib
from collections import Counter
import random
import struct
import tempfile
import time
import zlib
from pathlib import Path

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report
from probe_runtime import Measurements


class StripWindow(Measurements):
    def pointer(self, command):
        result = self.pointer_file.with_suffix(".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        wait_until(result.exists, interval=.004, message=f"the window to answer {command!r}")
        return result.read_text()

    def find(self, label):
        value = self.pointer(f"find {label}")
        return value if value != "none" else None

    def visible(self, label):
        # The active tab stays in the accessibility tree offscreen.
        # Hit-test actual window coordinates to distinguish it.
        frame = self.find(label)
        if frame is None:
            return False
        x, y, _, h = map(float, frame.split())
        return x >= 0 and y >= 0 and self.pointer(f"probe {x + 12} {y + h / 2}") == f"label:{label}"

    def start_window(self, stack, server, sidebar):
        self.pointer_file = Path(stack.enter_context(tempfile.TemporaryDirectory())) / "pointer"
        self.server = stack.enter_context(contextlib.closing(server))
        self.m = stack.enter_context(contextlib.closing(Merlin(
            self.server, **self.local_profile, implicit_start=True, throttle_inactive=True,
            extra_env={"MERLIN_E2E_POINTER": str(self.pointer_file)})))
        self.m.command("vertical-tabs on" if sidebar else "vertical-tabs off")
        expected = "sidebar" if sidebar else "top"
        wait_until(lambda: self.m.snapshot()["modal"].get("tabLayout") == expected, message=f"{expected} layout")


class Scroll(StripWindow):
    def test_horizontal(self):
        self.sweeps("strip")

    def test_vertical(self):
        self.sweeps("sidebar")

    def sweeps(self, layout):
        sidebar = layout == "sidebar"
        with contextlib.ExitStack() as stack:
            self.start_window(stack, PageServer(), sidebar)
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

            wait_until(lambda: self.visible("Finish"), message="last marker")
            self.ok(self.m.shell_call("tabs.activate", {"tabId": tabs[0]["id"]}))
            wait_until(lambda: self.m.snapshot()["activeTabId"] == tabs[0]["id"], message="first tab active")
            wait_until(lambda: self.visible("Begin"), message="first marker")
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
                wait_until(lambda: self.visible(target), timeout=3, message=f"{target} at end of sweep")
                self.assertFalse(self.visible(hidden))
            self.resources(f"{layout}-scroll-work", before, self.sample())
            self.assertEqual([t["id"] for t in self.m.snapshot()["tabs"]], [t["id"] for t in tabs])
            self.assertEqual(str(self.m.active_tab()["id"]), str(tabs[0]["id"]))
            report(stage=f"{layout}-scroll-done", n=count, events=len(directions) * steps, **self.memory(2))


def icon_png(seed):
    """A reproducible, opaque 32x32 icon with a different palette per page."""
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    rng = random.Random(seed)
    colors = [rng.randbytes(3) + b"\xff" for _ in range((2, 6, 12, 32)[seed % 4])]
    pixels = b"".join(b"\0" + b"".join(rng.choice(colors) for _ in range(32)) for _ in range(32))
    header = struct.pack(">IIBBBBB", 32, 32, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b"")


class IconPages(PageServer):
    def __init__(self, labels):
        self.icons = {f"/icon/{name}.png": icon_png(i) for i, name in enumerate(labels)}
        super().__init__()

    def respond(self, host, path):
        if path in self.icons:
            return 200, "image/png", self.icons[path], {"Cache-Control": "max-age=3600"}
        return super().respond(host, path)

    def hits(self):
        return Counter(req.path for req in self.requests_to("/icon/row"))


class Icons(StripWindow):
    def test_sidebar(self):
        labels = [f"row{i:03}" for i in range(96)]
        with contextlib.ExitStack() as stack:
            self.start_window(stack, IconPages(labels), sidebar=True)
            before = self.sample()
            for i, name in enumerate(labels):
                url = self.server.url("/icon-page?name=" + name)
                self.ok(self.m.browserctl("open", url=url, where="background" if i else "current"))
                if i % 10 == 9:
                    wait_until(lambda: len(self.server.hits()) >= i - 5, timeout=18, message="icon responses")

            def ready():
                tabs = self.m.snapshot()["tabs"]
                return tabs if len(tabs) == len(labels) and all(t.get("favicon") for t in tabs) else None

            tabs = wait_until(ready, timeout=25, message="all tab icons")
            self.resources("icons-fill", before, self.sample())
            self.assertCountEqual([row["title"] for row in tabs], labels)
            self.assertEqual(len({row["favicon"] for row in tabs}), len(labels))
            for row in tabs[::13]:
                icon = self.m.shell_call("favicons.get", {"tabId": row["id"]})["result"]
                self.assertEqual(icon["key"], row["favicon"])
                self.assertTrue(icon["url"].startswith("data:image/png;base64,"))
            self.ok(self.m.shell_call("tabs.activate", {"tabId": tabs[0]["id"]}))
            wait_until(lambda: self.visible(tabs[0]["title"]), message="first marker")
            x, y, w, h = map(float, self.find(tabs[0]["title"]).split())
            at = f"{x + w / 2} {y + h / 2}"
            report(stage="icons-ready", count=len(tabs), **self.memory(2))
            for stage, rounds in [("icons-warm", 1), ("icons-scroll", 4)]:
                before = self.sample()
                for sign, target in [(-1, tabs[-1]), (1, tabs[0])] * rounds:
                    for _ in range(10):
                        self.pointer(f"scroll {at} {sign * 520} 0")
                    wait_until(lambda: self.visible(target["title"]), timeout=4, message=target["title"])
                self.resources(stage, before, self.sample())
            self.assertEqual(self.server.hits(), Counter(self.server.icons.keys()))
            self.assertEqual([t["id"] for t in self.m.snapshot()["tabs"]], [t["id"] for t in tabs])
            self.assertEqual(str(self.m.active_tab()["id"]), str(tabs[0]["id"]))
            report(stage="icons-done", count=len(tabs), **self.memory(2))
