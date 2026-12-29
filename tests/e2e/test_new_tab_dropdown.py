"""Echo's field on a new tab page opens into a panel like the address
field's: the suggestions are in it, in line with what is typed, and the rest
of the address Return would open is filled in."""

from __future__ import annotations

import time
import unittest

from test_appearance import liquid_glass
from test_shortcuts import WindowKeysCase

FIELD = "Search or enter an address"
WIDTH, HEIGHT, ROW = 510, 58, 42


class NewTabDropdownTest(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/icon-page?name=Alpha", host="tulips.test")
        self.browser.browserctl("open", url=self.server.url("/icon-page?name=Beta"), where="tab")
        self.active("Beta")
        self.new_tab()

    def frame(self, label: str) -> tuple[float, ...]:
        return tuple(map(float, self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, label).split()))

    def still(self, label: str) -> tuple[float, ...]:
        """Its frame once it has stopped moving."""
        return self.wait(lambda: (f := self.frame(label)) == self.frame(label) and f, f"{label} to hold still")

    def selected(self) -> str:
        return self.pointer("selected Suggestions")

    def ask(self, title: str) -> None:
        """Types `title`. The first letters after a launch only start the
        history index: like anyone typing, let it load before the last one."""
        self.pointer(f"type {title[:-1]}")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        time.sleep(0.5)
        self.pointer(f"type {title[-1]}")
        self.wait(lambda: self.selected() != "none", "a chosen row")

    def choose(self, title: str) -> str:
        """Asks for `title`, moves to its open tab's row and returns what it says."""
        self.ask(title)
        for _ in range(8):
            time.sleep(0.1)
            row = self.selected()
            if row.startswith(title) and row.endswith("Switch to tab"):
                return row
            self.pointer("key down")
        self.fail(f"{title}'s open tab wasn't offered: {row}")

    def test_the_field_stays_put_and_the_list_opens_under_it(self) -> None:
        before = self.still(FIELD)
        self.ask("Alpha")
        rows = self.still("Suggestions")
        self.assertEqual(self.frame(FIELD), before, "the field holds still")
        self.assertEqual(rows[2], WIDTH)
        self.assertAlmostEqual(rows[1], before[1] + before[3] / 2 + HEIGHT / 2, delta=0.6, msg="right under the field")
        # Whole rows, and as much room under the last as at their sides.
        self.assertEqual((rows[3] - 6) % ROW, 0)
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Suggestions"), "Escape to empty the field")
        self.assertEqual(self.still(FIELD), before)

    def test_a_row_switches_to_its_open_tab(self) -> None:
        self.click(self.choose("Alpha"))
        self.active("Alpha")

    def test_command_says_it_opens_the_tab_again_and_does(self) -> None:
        row = self.choose("Alpha")
        self.shortcut("cmd-down")
        self.addCleanup(self.shortcut, "cmd-up")
        self.wait(lambda: self.selected() == row.replace("Switch to tab", "Open again"), "the row to say what Command-Return does")
        self.shortcut("cmd-up")
        self.wait(lambda: self.selected() == row, "the row to say what Return does")
        self.pointer("key cmd-return")
        self.wait(lambda: [tab["title"] for tab in self.browser.tabs()].count("Alpha") == 2, "a second copy")

    def test_the_pointer_over_a_row_leaves_the_chosen_one(self) -> None:
        self.ask("Alpha")
        x, y, w, h = self.still("Suggestions")
        chosen = self.selected()
        self.addCleanup(self.pointer, "move -1 -1")
        for down in range(ROW // 2, int(h), ROW):
            self.pointer(f"move {x + w / 2} {y + down}")
            self.assertEqual(self.selected(), chosen)

    def test_tab_takes_the_rest_of_the_address(self) -> None:
        host = self.server.url("/", "tulips.test").removeprefix("http://").rstrip("/")
        self.pointer("type tulips.te")
        self.wait(lambda: self.selected().startswith(host), "the site to be offered")
        self.pointer("key tab")
        # What is typed next goes after the whole of it.
        self.pointer("type /page?after-the-rest")
        url = self.server.url("/page?after-the-rest", "tulips.test")
        self.wait(lambda: "after-the-rest" in self.selected(), "the longer address")
        self.pointer("key return")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the address to open")

    def test_backspace_turns_the_rest_down(self) -> None:
        self.pointer("type tulips.te")
        host = self.server.url("/", "tulips.test").removeprefix("http://").rstrip("/")
        self.wait(lambda: self.selected().startswith(host), "the site to be offered")
        self.pointer("key backspace")
        self.wait(lambda: self.selected() == "tulips.te", "a search for what is left")

    def test_each_new_tab_starts_empty(self) -> None:
        self.pointer("type Alpha")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        self.shortcut("cmd-t")
        self.wait(lambda: len(self.browser.tabs()) == 4, "another new tab")
        self.wait(lambda: not self.drawn("Suggestions"), "an empty field")
        self.click(self.choose("Beta"))
        self.active("Beta")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_one_sheet_of_glass_holds_the_field_and_its_list(self) -> None:
        def sheets() -> list[tuple[float, ...]]:
            plates = [tuple(map(float, line.split())) for line in self.pointer("glass").splitlines()]
            return [plate[:4] for plate in plates if plate[2] == WIDTH]

        if self.pointer("glass") == "reduced":
            self.skipTest("macOS suppresses glass")
        field = self.still(FIELD)
        self.wait(lambda: [plate[3] for plate in sheets()] == [HEIGHT], "the field's glass")
        self.assertAlmostEqual(sheets()[0][1] + HEIGHT / 2, field[1] + field[3] / 2, delta=0.6)
        self.ask("Alpha")
        rows = self.still("Suggestions")
        self.wait(lambda: [plate[3] for plate in sheets()] == [HEIGHT + rows[3]], "the same glass round its list")


if __name__ == "__main__":
    unittest.main()
