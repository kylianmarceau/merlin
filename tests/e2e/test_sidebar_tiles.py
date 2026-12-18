"""Pinned tiles and ordinary tabs in the native sidebar and top strip."""

from __future__ import annotations

import unittest

from test_shortcuts import WindowKeysCase


PINS = ("Atlas", "Calendar", "Mail", "Maps", "Notes")


class SidebarTilesTest(WindowKeysCase):
    def frame(self, label: str) -> tuple[float, float, float, float]:
        frame = self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, f"{label} to appear")
        x, y, width, height = map(float, frame.split())
        return x, y, width, height

    def assert_balanced_tiles(self) -> None:
        edge, _, handle, _ = self.frame("Resize sidebar")
        centre = (edge + handle / 2) / 2
        tiles = [self.frame(name) for name in PINS]
        _, _, width, height = tiles[0]
        self.assertGreater(width, 0)
        self.assertGreater(height, 0)
        for row in (tiles[:3], tiles[3:]):
            for x, y, w, h in row:
                self.assertAlmostEqual(y, row[0][1], delta=0.5)
                self.assertAlmostEqual(w, width, delta=1)
                self.assertAlmostEqual(h, height, delta=1)
            for left, right in zip(row, row[1:]):
                self.assertLessEqual(left[0] + left[2], right[0])
            self.assertAlmostEqual((row[0][0] + row[-1][0] + row[-1][2]) / 2, centre, delta=1)
        self.assertLessEqual(tiles[0][1] + height, tiles[3][1])
        self.assertLessEqual(tiles[3][1] + height, self.frame("Draft")[1])

    def test_five_pins_and_active_rows_across_layouts(self) -> None:
        browser = self.browser
        browser.command("vertical-tabs off")
        browser.open("/icon-page?name=Draft")
        for name in (*PINS, "Review"):
            url = self.server.url(f"/icon-page?name={name}")
            self.assertTrue(browser.browserctl("open", url=url, where="background")["ok"])
        self.wait(lambda: {t["title"] for t in browser.tabs()} == {"Draft", *PINS, "Review"}, "all seven tabs")
        ids = {tab["title"]: tab["id"] for tab in browser.snapshot()["tabs"]}
        for name in PINS:
            self.assertTrue(browser.shell_call("tabs.pin", {"tabId": ids[name], "pinned": True})["ok"])
        self.wait(lambda: self.drawn("Pinned: Notes"), "the last pin in the strip")

        browser.command("vertical-tabs on")
        self.assert_balanced_tiles()
        # Hit the outer tiles of both rows, including the offset last row.
        for name in ("Atlas", "Maps", "Notes", "Review", "Draft"):
            self.click(name)
            self.active(name)
            self.pointer("move -1 -1")
            for row in ("Review", "Draft"):
                self.wait(lambda: self.drawn(f"Close {row}") == (name == row),
                          f"only the active row to retain its close button after selecting {name}")

        original = browser.snapshot()["appearance"]
        self.addCleanup(browser.shell_call, "appearance.set", original)
        appearance = {**original, "mode": "light" if original["mode"] == "dark" else "dark", "accent": "ruby"}
        self.assertTrue(browser.shell_call("appearance.set", appearance)["ok"])
        browser.command("vertical-tabs off")
        self.wait(lambda: self.pointer("state Draft") == "1", "Draft selected in the top strip")
        self.click("Pinned: Notes")
        self.active("Notes")
        self.wait(lambda: self.pointer("state Pinned: Notes") == "1", "Notes selected in the top strip")

        browser.command("vertical-tabs on")
        self.assert_balanced_tiles()
        self.assertEqual(browser.snapshot()["appearance"], appearance)
        self.assertEqual(browser.active_tab()["title"], "Notes")
        self.assertEqual([tab["title"] for tab in browser.tabs() if tab["pinned"]], list(PINS))
        self.click("Review")
        self.active("Review")


if __name__ == "__main__":
    unittest.main()
