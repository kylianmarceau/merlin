"""The field that opens a compact window from any app: what it suggests, what
Return opens, and the way from that window into a tab.

The shortcut itself is macOS's to deliver, so the field is opened as it would.
"""

from __future__ import annotations

import unittest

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
        self.wait(lambda: "Lighthouse" in self.field("texts"), "the page to be suggested")
        self.field("type e")
        self.field("key down")
        self.field("key return")
        self.wait(lambda: (page := self.compact()) and page["url"].startswith(url.split("?")[0].rsplit("/", 1)[0]),
                  "a page of that site")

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
        self.wait(lambda: self.pointer("compact texts") == "none", "the compact window to go")
        self.before = {page["targetId"] for page in self.browser.cdp.pages()}


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
