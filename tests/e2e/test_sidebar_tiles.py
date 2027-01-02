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

    def top_pin_frames(self) -> list[tuple[float, float, float, float]]:
        seen = [[]]
        self.wait(lambda: seen.append([self.frame(f"Pinned: {name}") for name in PINS]) or seen[-1] == seen[-2], "the pins to rest")
        frames = seen[-1]
        for name, (x, y, w, h) in zip(PINS, frames):
            self.assertEqual(self.pointer(f"probe {x + w / 2} {y + h / 2}"), f"label:Pinned: {name}")
        for left, right in zip(frames, frames[1:]):
            self.assertLessEqual(left[0] + left[2], right[0])
            self.assertEqual(left[1:], right[1:])
        return frames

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
        frames = self.top_pin_frames()
        new_tab = self.frame("New tab")
        address = self.frame("Address and search")[1::2]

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
        self.frame("Pinned: Atlas")  # Draft also exists in the sidebar during the switch.
        self.wait(lambda: self.pointer("state Draft") == "1", "Draft selected in the top strip")
        for name in ("Atlas", "Mail", "Draft", "Notes"):
            label = f"Pinned: {name}" if name in PINS else name
            self.click(label)
            self.active(name)
            self.pointer("move -1 -1")
            self.wait(lambda: self.pointer(f"state {label}") == "1", f"{name} selected in the top strip")
            self.assertEqual(browser.snapshot()["activeTabId"], ids[name])
            selected = [pin for pin in PINS if self.pointer(f"state Pinned: {pin}") == "1"]
            self.assertEqual(selected, [name] if name in PINS else [])
        self.assertEqual(self.top_pin_frames(), frames)
        self.assertEqual(self.frame("New tab"), new_tab)
        self.assertEqual(self.frame("Address and search")[1::2], address)

        browser.command("vertical-tabs on")
        self.assert_balanced_tiles()
        self.assertEqual(browser.snapshot()["appearance"], appearance)
        self.assertEqual(browser.active_tab()["title"], "Notes")
        self.assertEqual([tab["title"] for tab in browser.tabs() if tab["pinned"]], list(PINS))
        browser.command("vertical-tabs off")
        self.wait(lambda: self.pointer("state Pinned: Notes") == "1", "the sidebar selection to reach the strip")
        self.assertEqual(browser.snapshot()["activeTabId"], ids["Notes"])
        self.assertTrue(browser.shell_call("appearance.set", original)["ok"])
        self.wait(lambda: browser.snapshot()["appearance"] == original, "the original theme in the strip")
        self.assertEqual(self.top_pin_frames(), frames)
        self.assertEqual(self.pointer("state Pinned: Notes"), "1")
        self.assertEqual(browser.snapshot()["activeTabId"], ids["Notes"])
        browser.command("vertical-tabs on")
        self.frame("Resize sidebar")
        self.click("Review")
        self.active("Review")


class FavouriteFolderTest(WindowKeysCase):
    """A favourite held over another makes a folder of the two. Its tile opens
    what it holds and closes it again, beside the folded sidebar too."""

    FAVOURITES = ("Atlas", "Mail", "Notes")
    FOLDER = "2 Favourites folder"

    def setUp(self) -> None:
        super().setUp()
        browser = self.browser
        browser.command("vertical-tabs on")
        browser.open("/icon-page?name=Draft")
        for name in self.FAVOURITES:
            # A folder keeps its members by site and path, past the test that made it:
            # each has a site of its own, in each test.
            site = f"{name}-{self._testMethodName.split('_')[1]}.localhost".lower()
            url = self.server.url(f"/icon-page?name={name}", host=site)
            self.assertTrue(browser.browserctl("open", url=url, where="background")["ok"])
        self.wait(lambda: {t["title"] for t in browser.tabs()} == {"Draft", *self.FAVOURITES}, "all four tabs")
        ids = {tab["title"]: tab["id"] for tab in browser.snapshot()["tabs"]}
        for name in self.FAVOURITES:
            self.assertTrue(browser.shell_call("tabs.pin", {"tabId": ids[name], "pinned": True})["ok"])
        self.wait(lambda: sum(tab["pinned"] for tab in browser.tabs()) == 3, "the three favourites")
        places = [[], [""]]
        self.wait(lambda: places.append([self.pointer(f"find {name}") for name in self.FAVOURITES])
                  or "none" not in places[-1] and places[-1] == places[-2], "their tiles to rest")

    def middle(self, label: str) -> tuple[float, float]:
        # At rest: folding the sidebar moves its tiles, and a press halfway lands on the next one.
        places = ["none"]
        self.wait(lambda: places.append(self.pointer(f"find {label}")) or "none" != places[-1] == places[-2], f"{label} to rest")
        x, y, width, height = map(float, places[-1].split())
        return x + width / 2, y + height / 2

    def fold(self) -> None:
        (x, y), (to_x, to_y) = self.middle("Atlas"), self.middle("Mail")
        self.assertEqual(self.pointer(f"dragwait {x} {y} {to_x} {to_y} 900"), "ok")
        self.wait(lambda: self.drawn(self.FOLDER), "the two to make a folder")
        self.pointer("move 700 400")
        self.wait(lambda: not self.drawn("Atlas"), "their own tiles to go")

    def opens_and_closes(self) -> None:
        self.click(self.FOLDER)
        self.wait(lambda: self.drawn("Atlas") and self.drawn("Mail"), "the folder to show what it holds")
        self.assertTrue(self.drawn(self.FOLDER), "its tile stays where it was")
        self.click(self.FOLDER)
        self.wait(lambda: not self.drawn("Atlas") and not self.drawn("Mail"), "the same press to close it")

    def test_its_tile_opens_and_closes_it(self) -> None:
        self.fold()
        self.assertTrue(self.drawn("Notes"), "the third favourite is still a tile of its own")
        self.opens_and_closes()
        self.shortcut("cmd-s")
        self.wait(lambda: self.browser.snapshot()["modal"].get("sidebarHidden") is True, "the sidebar to fold")
        # It says so before it moves: an icon's tile is narrower than the one pressed until now.
        self.wait(lambda: float(self.pointer(f"find {self.FOLDER}").split()[2]) <= 60, "its tile to be an icon's")
        self.opens_and_closes()

    def test_choosing_one_of_its_tabs_closes_it(self) -> None:
        self.fold()
        self.click(self.FOLDER)
        self.click("Mail")
        self.active("Mail")
        self.wait(lambda: not self.drawn("Atlas"), "the folder to close")
        self.assertTrue(self.drawn(self.FOLDER), "its tile stays")

    def test_escape_closes_it_and_ungrouping_ends_it(self) -> None:
        self.fold()
        self.click(self.FOLDER)
        self.wait(lambda: self.drawn("Atlas"), "the folder to open")
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Atlas"), "Escape to close it")
        x, y = self.middle(self.FOLDER)
        self.pointer("pick Ungroup Folder")
        self.pointer(f"rightclick {x} {y}")
        self.wait(lambda: self.drawn("Atlas") and self.drawn("Mail"), "both to be tiles again")
        self.assertFalse(self.drawn(self.FOLDER))


del WindowKeysCase


if __name__ == "__main__":
    unittest.main()
