"""The address field opens into a panel while it is typed in: its text stays
where it was, the suggestions line up with it, and it closes back into place."""

from __future__ import annotations

import unittest

from test_shortcuts import WindowKeysCase

FIELD = "Address and search"


class AddressPanelTest(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/icon-page?name=Alpha")
        self.browser.browserctl("open", url=self.server.url("/icon-page?name=Beta"), where="tab")
        self.active("Beta")

    def frame(self, label: str) -> tuple[float, ...]:
        return tuple(map(float, self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, label).split()))

    def sides(self):
        """With the address in the toolbar, then in the sidebar."""
        layout = self.browser.snapshot()["modal"]["tabLayout"]
        self.addCleanup(self.browser.command, "vertical-tabs off" if layout == "top" else "vertical-tabs on")
        for vertical in ("off", "on"):
            self.browser.command(f"vertical-tabs {vertical}")
            self.wait(lambda: (self.frame(FIELD)[2] < 400) == (vertical == "on"), "the address to reach its place")
            yield vertical

    def choose(self, title: str) -> str:
        """Moves to the row for `title`'s open tab and returns what it says."""
        for _ in range(8):
            row = self.pointer("selected Suggestions")
            if row.startswith(title) and row.endswith("Switch to tab"):
                return row
            self.pointer("key down")
        self.fail(f"{title}'s open tab wasn't offered: {row}")

    def test_the_address_stays_put_and_the_rows_line_up_with_it(self) -> None:
        for side in self.sides():
            before = self.frame(FIELD)
            self.click(FIELD)
            self.pointer("type Alpha")
            rows = self.frame("Suggestions")
            during = self.frame(FIELD)
            self.assertAlmostEqual(during[0], before[0], delta=0.6, msg="the text holds still")
            self.assertAlmostEqual(during[1] + during[3] / 2, before[1] + before[3] / 2, delta=1, msg=side)
            # Room round the field, and the list right under the panel's line.
            self.assertLess(rows[0], before[0])
            self.assertGreater(rows[1], before[1] + before[3])
            self.assertGreaterEqual(rows[2], before[2] if side == "off" else 520)
            self.pointer("key escape")
            self.wait(lambda: not self.drawn("Suggestions") and self.frame(FIELD) == before, "the field to close")

    def test_a_press_on_the_page_closes_it(self) -> None:
        for _ in self.sides():
            before = self.frame(FIELD)
            self.click(FIELD)
            self.pointer("type Alpha")
            rows = self.frame("Suggestions")
            self.pointer(f"click {rows[0] + rows[2] / 2} {rows[1] + rows[3] + 120}")
            self.wait(lambda: not self.drawn("Suggestions") and self.frame(FIELD) == before, "the field to close")
            # It opens again with the whole address, and nothing listed yet.
            self.click(FIELD)
            self.assertFalse(self.drawn("Suggestions"))
            self.pointer("key escape")

    def test_rows_switch_to_an_open_tab(self) -> None:
        for _ in self.sides():
            beta = next(tab for tab in self.browser.snapshot()["tabs"] if tab["title"] == "Beta")
            self.browser.shell_call("tabs.activate", {"tabId": beta["id"]})
            self.active("Beta")
            self.click(FIELD)
            self.pointer("type Alpha")
            self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
            self.click(self.choose("Alpha"))
            self.active("Alpha")
            self.assertEqual(len(self.browser.tabs()), 2)

    def test_command_says_it_opens_the_tab_again_and_does(self) -> None:
        self.click(FIELD)
        self.pointer("type Alpha")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        row = self.choose("Alpha")
        self.shortcut("cmd-down")
        self.addCleanup(self.shortcut, "cmd-up")
        self.wait(lambda: self.pointer("selected Suggestions") == row.replace("Switch to tab", "Open again"),
                  "the row to say what Command-Return does")
        self.shortcut("cmd-up")
        self.wait(lambda: self.pointer("selected Suggestions") == row, "the row to say what Return does")
        self.pointer("key cmd-return")
        self.wait(lambda: [tab["title"] for tab in self.browser.tabs()].count("Alpha") == 2, "a second copy")


if __name__ == "__main__":
    unittest.main()
