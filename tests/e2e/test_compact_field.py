"""The field that opens a compact window from any app: what it suggests, what
Return opens, and the way from that window into a tab.

The shortcut itself is macOS's to deliver, so the field is opened as it would.
"""

from __future__ import annotations

import tempfile
import time
import unittest
from pathlib import Path

from test_shortcuts import WindowKeysCase

FIELD = "Search or enter an address"


class CompactFieldTest(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/page")
        self.before = {page["targetId"] for page in self.browser.cdp.pages()}
        self.addCleanup(self.close_all)

    def field(self, command: str) -> str:
        return self.pointer(f"field {command}")

    def is_open(self) -> bool:
        return self.field(f"find {FIELD}") != "none"

    def show(self) -> None:
        self.assertTrue(self.browser.shell_call("test.shell", {"action": "openCompactField"})["ok"])
        self.wait(self.is_open, "the field to open")

    def compact(self) -> dict | None:
        """The page of the compact window, once there is one."""
        return next((page for page in self.browser.cdp.pages() if page["targetId"] not in self.before), None)

    def close_all(self) -> None:
        if self.is_open():
            self.field("key escape")
        if page := self.compact():
            self.browser.cdp.call("Target.closeTarget", {"targetId": page["targetId"]})

    def test_return_opens_the_page_in_a_compact_window(self) -> None:
        tabs = len(self.browser.tabs())
        self.show()
        url = self.server.url("/doc", "compact.localhost")
        self.field(f"type {url}")
        self.field("key return")
        self.wait(lambda: (page := self.compact()) and page["url"] == url, "the compact window")
        self.wait(lambda: not self.is_open(), "the field to go")
        self.assertEqual(len(self.browser.tabs()), tabs, "it is in no window's tabs")

    def test_what_was_visited_is_suggested(self) -> None:
        url = self.server.url("/icon-page?name=Lighthouse", "lighthouse.localhost")
        self.browser.open("/icon-page?name=Lighthouse", "lighthouse.localhost")
        self.browser.open("/page")
        self.show()
        self.field("type lighthous")
        self.wait(lambda: "Lighthouse, lighthouse.localhost" in self.field("names"), "the page to be suggested")
        row = next(name for name in self.field("names").split("\n") if name.startswith("Lighthouse, "))
        x, y, w, h = map(float, self.field(f"find {row}").split())
        self.field(f"click {x + w / 2} {y + h / 2}")
        self.wait(lambda: (page := self.compact()) and page["url"] == url, "that page in a compact window")

    def test_escape_folds_the_opening_window_back_into_the_field(self) -> None:
        url = self.server.url("/doc", "folded.localhost")
        # More than once: the second Escape can come before the field is drawn again.
        for _ in range(5):
            self.show()
            self.field(f"type {url}")
            self.field("key return")
            self.field("key escape")
            self.wait(lambda: url in self.field("names"), "what was typed to be there again")
            self.wait(lambda: self.pointer("compact names") == "none", "its window to go")
            self.assertIsNone(self.compact())
            self.field("key escape")
            self.wait(lambda: not self.is_open(), "Escape to close the field")

    def test_escape_and_the_shortcut_again_close_it(self) -> None:
        self.show()
        self.field("key escape")
        self.wait(lambda: not self.is_open(), "Escape to close it")
        self.show()
        self.browser.shell_call("test.shell", {"action": "openCompactField"})
        self.wait(lambda: not self.is_open(), "the shortcut to close it")
        self.assertIsNone(self.compact())

    def test_open_in_merlin_moves_it_to_a_tab(self) -> None:
        self.show()
        url = self.server.url("/doc", "moved.localhost")
        self.field(f"type {url}")
        self.field("key return")
        self.wait(self.compact, "the compact window")
        frame = self.wait(lambda: (f := self.pointer("compact find Open in Merlin")) != "none" and f, "the button")
        x, y, w, h = map(float, frame.split())
        self.pointer(f"compact click {x + w / 2} {y + h / 2}")
        self.wait(lambda: any(tab["url"] == url for tab in self.browser.snapshot()["tabs"]), "the page in a tab")
        self.wait(lambda: self.pointer("compact names") == "none", "the compact window to go")
        self.before = {page["targetId"] for page in self.browser.cdp.pages()}

    def test_a_window_a_page_opens_says_whose_it_is(self) -> None:
        self.browser.cdp.call("Runtime.evaluate", {
            "expression": "window.open('/doc', 'signin', 'width=500,height=400'); 0", "userGesture": True,
        }, self.browser.active_session())
        self.wait(self.compact, "the page's window")
        self.wait(lambda: "Show site information" in self.pointer("compact names"), "its bar")


class KeyboardTakenTest(WindowKeysCase):
    """The field takes the keyboard from the window behind it, as another app does."""

    @classmethod
    def setUpClass(cls) -> None:
        directory = tempfile.TemporaryDirectory(prefix="merlin-e2e-trace-")
        cls.addClassCleanup(directory.cleanup)
        cls.trace = Path(directory.name) / "trace"
        cls.extra_env = {"MERLIN_STARTUP_TRACE": str(cls.trace)}
        super().setUpClass()

    def test_suggestions_close_and_the_interface_carries_on(self) -> None:
        self.browser.open("/page")
        self.pointer("front")
        self.pointer("key cmd-l")
        self.pointer("type loca")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        self.pointer("away")
        self.wait(lambda: not self.drawn("Suggestions"), "them to close")
        time.sleep(0.5)
        self.assertNotIn("rebuilt", self.trace.read_text(), "the interface started again")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
