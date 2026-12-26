"""The folded sidebar: Command-S leaves a column of icons beside the page.
Pointing at it slides the names out over the page, moving neither the icons
nor the page, and leaving it puts them away.
"""

from __future__ import annotations

import time
import unittest

from test_shortcuts import WindowKeysCase

SETTLED = 0.8


class FoldedSidebarTest(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.command("vertical-tabs on")
        self.open_tabs()
        self.pointer("move 700 400")
        self.fold(True)

    def hidden(self) -> bool:
        return self.browser.snapshot()["modal"].get("sidebarHidden") is True

    def fold(self, wanted: bool) -> None:
        if self.hidden() is not wanted:
            self.shortcut("cmd-s")
        self.wait(lambda: self.hidden() is wanted, "Command-S to be heard")
        time.sleep(SETTLED)

    def frame(self, label: str) -> tuple[float, ...]:
        found = self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, f"{label} to be drawn")
        return tuple(float(part) for part in found.split())

    def page(self) -> list[int]:
        return self.browser.eval("[innerWidth, innerHeight]")

    def test_icons_stay_and_the_page_gets_the_rest(self) -> None:
        folded = self.page()
        x, _, width, _ = self.frame("Beta")
        self.assertLess(x + width, 90, "the tab is an icon")
        self.fold(False)
        self.assertGreater(folded[0], self.page()[0] + 100)
        self.assertGreater(self.frame("Beta")[2], 140, "the tab has its name again")

    def test_pointing_brings_the_names_out_over_the_page(self) -> None:
        before, row = self.page(), self.frame("Beta")
        self.pointer("move 30 300")
        self.wait(lambda: self.frame("Beta")[2] > 140, "the names")
        time.sleep(SETTLED)
        self.assertAlmostEqual(self.frame("Beta")[1], row[1], delta=1, msg="the row moved")
        self.assertEqual(self.page(), before, "the page was laid out again")
        self.pointer("move 700 400")
        self.wait(lambda: self.frame("Beta")[2] < 90, "the names to leave")

    def test_an_icon_opens_its_tab(self) -> None:
        self.click("Beta")
        self.active("Beta")

    def test_it_can_be_kept_open(self) -> None:
        self.pointer("move 30 300")
        self.click("Keep sidebar open")
        self.wait(lambda: not self.hidden(), "the sidebar to stay")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
