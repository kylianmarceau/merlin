"""The Library as a person uses it: rows picked, swept aside and put back, a
list that is searched, and folders that are walked into and filled by hand.
Each test presses what is drawn and checks what the browser has kept.
"""

from __future__ import annotations

import unittest

from test_downloads import DownloadsTest
from test_shortcuts import WindowKeysCase

PICKED = "For the rows you picked"
DONE = "What was done"


class LibraryCase(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        self.addCleanup(self.close)

    def frame(self, label: str) -> list[float]:
        """Where `label` is once it has stopped moving."""
        places: list[str] = []

        def still() -> bool:
            places.append(self.pointer(f"find {label}"))
            return len(places) > 2 and places[-1] != "none" and len(set(places[-3:])) == 1

        self.wait(still, f"{label} to appear and settle")
        return [float(v) for v in places[-1].split()]

    def middle(self, label: str) -> tuple[float, float]:
        x, y, w, h = self.frame(label)
        return x + w / 2, y + h / 2

    def click(self, label: str) -> None:
        x, y = self.middle(label)
        self.pointer(f"click {x} {y}")

    def open(self, section: str) -> None:
        self.pointer("key cmd-y")
        self.wait(lambda: self.drawn("Close Library"), "the Library")
        if section != "History":
            self.click(section)

    def close(self) -> None:
        if self.drawn("Close Library"):
            self.click("Close Library")
            self.wait(lambda: not self.drawn("Close Library"), "the Library to close")

    def answer(self, method: str, **args):
        reply = self.browser.shell_call(method, args)
        self.assertTrue(reply.get("ok"), f"{method}: {reply}")
        return reply.get("result")


class HistoryTest(LibraryCase):
    def setUp(self) -> None:
        super().setUp()
        for name in ("Alpha", "Beta", "Gamma"):
            self.browser.open(f"/icon-page?name={name}")
        self.wait(lambda: self.visited() >= {"Alpha", "Beta", "Gamma"}, "the visits to be kept")
        self.open("History")

    def visited(self) -> set[str]:
        return {visit["title"] for visit in self.answer("history.search", text="")["items"]}

    def test_several_go_at_once_and_come_back(self) -> None:
        self.click("Pick Alpha")
        self.click("Pick Gamma")
        self.wait(lambda: self.drawn(PICKED), "what can be done with them")
        self.assertEqual([self.pointer(f"state Pick {name}") for name in ("Alpha", "Beta", "Gamma")], ["1", "0", "1"])
        self.click("Remove")
        self.wait(lambda: not self.drawn("Pick Alpha") and not self.drawn("Pick Gamma"), "the two rows to go")
        self.assertTrue(self.drawn("Pick Beta"))
        self.assertGreaterEqual(self.visited(), {"Alpha", "Gamma"}, "nothing is forgotten while it can be undone")
        self.click("Undo")
        self.wait(lambda: self.drawn("Pick Alpha") and self.drawn("Pick Gamma"), "the two rows to come back")
        # Left alone, the same press forgets them.
        self.click("Pick Alpha")
        self.click("Remove")
        self.wait(lambda: self.drawn(DONE), "the way back")
        self.close()
        self.wait(lambda: "Alpha" not in self.visited(), "closing the Library to settle it")
        self.assertGreaterEqual(self.visited(), {"Beta", "Gamma"})

    def test_a_row_swept_far_enough_goes(self) -> None:
        def sweep(label: str, far: int) -> None:
            """Two fingers go `far` points to the left on that row."""
            x, y = self.middle(label)
            self.pointer(f"scroll {x} {y} 0 1 began")
            for _ in range(6):
                self.pointer(f"scroll {x} {y} 0 {far // 6} changed")
            self.pointer(f"scroll {x} {y} 0 0 ended")

        rest = self.frame("Pick Beta")
        sweep("Pick Beta", 30)
        self.wait(lambda: self.frame("Pick Beta") == rest, "a small one to let it back")
        sweep("Pick Beta", 420)
        self.wait(lambda: not self.drawn("Pick Beta"), "the row to go")
        self.assertTrue(self.drawn("Pick Alpha"))
        self.click("Undo")
        self.wait(lambda: self.drawn("Pick Beta"), "the row to come back")

    def test_a_row_opens_its_page(self) -> None:
        self.click("Alpha, localhost")
        self.wait(lambda: self.browser.active_tab()["title"] == "Alpha", "the page")

    def test_a_day_is_counted_and_read_in_one_go(self) -> None:
        days = self.answer("history.days")
        self.assertEqual(len(days), 1, "everything here was today")
        self.assertGreaterEqual(days[0]["visits"], 3)
        back = self.answer("history.search", text="", until=days[0]["start"], maxResults=1)
        self.assertGreaterEqual(len(back["items"]), 3, "all of the day, however few are asked for at a time")

    def test_closing_the_window_settles_a_removal(self) -> None:
        self.click("Pick Alpha")
        self.click("Remove")
        self.wait(lambda: self.drawn(DONE), "the way back")
        self.browser.command("browser close-window")
        self.wait(lambda: not self.browser.cdp.targets(), "the window to close")
        self.browser.cdp.call("Target.createTarget", {"url": "about:blank", "newWindow": True})
        self.wait(lambda: "Alpha" not in self.visited(), "the visit to be forgotten")
        self.assertGreaterEqual(self.visited(), {"Beta", "Gamma"})


class DownloadSearchTest(LibraryCase):
    row = DownloadsTest.row
    status = DownloadsTest.status
    start = DownloadsTest.start

    def test_typing_finds_a_download(self) -> None:
        for name in ("tulips.bin", "windmill.bin"):
            download, _ = self.start(name)
            download.allow()
            self.status(name, "done")
        self.open("Downloads")
        self.frame("Open windmill.bin")
        self.click("Search downloads")
        self.pointer("type tulip")
        self.wait(lambda: not self.drawn("Open windmill.bin"), "the other one to go")
        self.assertTrue(self.drawn("Open tulips.bin"))


class BookmarksTest(LibraryCase):
    def setUp(self) -> None:
        super().setUp()
        self.top = self.answer("bookmarks.folder")
        self.bar = self.top["items"][0]
        folder = self.bar["id"]
        for title in ("Design", "Recipes"):
            self.answer("bookmarks.createFolder", parentId=folder, title=title)
        self.browser.open("/icon-page?name=Alpha")
        tab = self.browser.snapshot()["activeTabId"]
        self.answer("tabs.bookmark", tabId=tab, bookmarked=True)
        self.wait(lambda: "Alpha" in self.inside(folder), "the bookmark")
        self.addCleanup(self.clear, folder)

    def inside(self, folder: str) -> list[str]:
        return [item["title"] for item in self.answer("bookmarks.folder", folderId=folder)["items"]]

    def clear(self, folder: str) -> None:
        for item in self.answer("bookmarks.folder", folderId=folder)["items"]:
            self.answer("bookmarks.remove", id=item["id"])

    def row(self, title: str) -> str:
        """The name of `title`'s row: what it is called and what it says under it."""
        names = self.pointer("names").split("\n")
        return next((name for name in names if name.startswith(f"{title}, ")), "")

    def test_folders_are_walked_into_and_out_of(self) -> None:
        self.open("Bookmarks")
        self.click(self.wait(lambda: self.row(self.bar["title"]), "the bookmarks bar"))
        self.click(self.wait(lambda: self.row("Design"), "the folder in it"))
        self.wait(lambda: not self.row("Recipes") and self.drawn("Design"), "the empty folder, named in the path")
        self.click(self.bar["title"])
        self.wait(lambda: self.row("Recipes"), "the way back by its name")

    def test_a_bookmark_is_dragged_into_a_folder_and_back(self) -> None:
        self.open("Bookmarks")
        self.click(self.wait(lambda: self.row(self.bar["title"]), "the bookmarks bar"))
        row = self.wait(lambda: self.row("Alpha"), "the bookmark")
        (x, y), (_, to) = self.middle(row), self.middle(self.row("Recipes"))
        # Held over the folder's middle a moment: on its edges it would go beside it.
        self.pointer(f"dragwait {x} {y} {x} {to} 400")
        recipes = next(item["id"] for item in self.answer("bookmarks.folder", folderId=self.bar["id"])["items"]
                       if item["title"] == "Recipes")
        self.wait(lambda: self.inside(recipes) == ["Alpha"], "the bookmark to be in the folder")
        self.assertNotIn("Alpha", self.inside(self.bar["id"]))
        self.click("Undo")
        self.wait(lambda: self.inside(self.bar["id"]) == ["Design", "Recipes", "Alpha"], "it to be back where it was")

    def test_a_bookmark_is_dragged_to_another_place(self) -> None:
        self.open("Bookmarks")
        self.click(self.wait(lambda: self.row(self.bar["title"]), "the bookmarks bar"))
        row = self.wait(lambda: self.row("Alpha"), "the bookmark")
        x, y = self.middle(row)
        _, top, _, _ = self.frame(self.row("Design"))
        self.pointer(f"dragwait {x} {y} {x} {top - 2} 200")
        self.wait(lambda: self.inside(self.bar["id"]) == ["Alpha", "Design", "Recipes"], "the bookmark to be the first")
        self.wait(lambda: self.row("Alpha"), "the row to have settled")
        self.assertLess(self.frame(self.row("Alpha"))[1], self.frame(self.row("Design"))[1])


del DownloadsTest, WindowKeysCase

if __name__ == "__main__":
    unittest.main()
