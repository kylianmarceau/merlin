"""Hidden tabs coming out of the window's edge: the sidebar, or the strip
across the top, is brought out by the pointer at the edge or just past it,
stays while it is in use, and can be kept open from there. The page takes
the room as the tabs give it up, a frame at a time, and isn't laid out at
all for a look.

The pointer is the instance's own (background_app.m, MERLIN_E2E_POINTER).
"""

from __future__ import annotations

import shutil
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

# Every size the page is given, whether or not it draws in between.
WATCH = """(() => {
  let last = innerWidth + 'x' + innerHeight;
  window.sizes = [];
  setInterval(() => {
    const size = innerWidth + 'x' + innerHeight;
    if (size !== last) sizes.push(last = size);
  }, 4);
})()"""

# Longer than any of these moves takes, and the pause before the tabs leave.
SETTLED = 0.8


class HiddenTabsTest(MerlinTestCase):
    # Whether the page is seen on its way.
    moves = True
    # The sidebar goes altogether, instead of folding to its icons.
    shell_preferences = {"sidebarFold": "hidden"}

    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences, shell_preferences=cls.shell_preferences)
        except BaseException:
            cls.server.close()
            shutil.rmtree(cls.pointer_dir, ignore_errors=True)
            raise

    @classmethod
    def tearDownClass(cls) -> None:
        super().tearDownClass()
        shutil.rmtree(cls.pointer_dir, ignore_errors=True)

    def setUp(self) -> None:
        super().setUp()
        if self.pointer("leave -100 -100") == "unknown":
            self.skipTest("the harness moves the pointer only in the GPUI shell")
        self.browser.open("/page")
        self.layout("on", hidden=False)

    def pointer(self, command: str) -> str:
        result = Path(str(self.pointer_file) + ".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        wait_until(result.exists, message=f"the window to answer {command!r}")
        return result.read_text()

    def layout(self, side: str, hidden: bool) -> None:
        """The tabs in the sidebar (`side` on) or across the top, shown or hidden."""
        self.pointer("move 700 400")
        self.browser.command(f"vertical-tabs {side}")
        self.hide(hidden)
        time.sleep(SETTLED)

    def hidden(self) -> bool:
        return self.browser.snapshot()["modal"].get("sidebarHidden") is True

    def hide(self, hidden: bool = True) -> None:
        if self.hidden() != hidden:
            self.browser.command("sidebar")
            self.wait(lambda: self.hidden() == hidden, "the tabs to be hidden or shown")

    def shown(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def frame(self, label: str) -> tuple[float, float, float, float]:
        self.wait(lambda: self.shown(label), f"{label!r} to be drawn")
        x, y, width, height = map(float, self.pointer(f"find {label}").split())
        return x, y, width, height

    def press(self, label: str) -> None:
        x, y, width, height = self.frame(label)
        self.pointer(f"click {x + width / 2} {y + height / 2}")

    def out(self, wanted: bool = True) -> None:
        self.wait(lambda: self.shown("New tab") == wanted, f"the tabs to be {'out' if wanted else 'away'}")

    def bring_out(self, edge: str = "move 1 300", inside: str = "move 100 300") -> None:
        """The pointer to the edge and on to the tabs, once they have stopped there."""
        self.pointer(edge)
        self.out()
        self.pointer(inside)
        time.sleep(SETTLED)

    def stays_out(self) -> None:
        time.sleep(SETTLED)
        self.assertTrue(self.shown("New tab"), "the tabs left")

    def sizes(self) -> list[str]:
        time.sleep(SETTLED)
        return self.browser.eval("sizes.splice(0)")

    def grown(self, side: str, grows: bool, message: str) -> None:
        """The page went one way only, and ended there."""
        axis = 0 if side == "on" else 1
        sizes = [int(size.split("x")[axis]) for size in self.sizes()]
        self.assertGreaterEqual(len(sizes), 1, message)
        if self.moves:
            self.assertGreater(len(sizes), 1, f"{message}: the page jumped to its size")
        self.assertEqual(sizes, sorted(sizes, reverse=not grows), message)
        self.assertEqual(sizes[-1], self.browser.eval("innerHeight" if axis else "innerWidth"), message)

    def test_the_page_grows_and_shrinks_with_the_tabs(self) -> None:
        for side, edge, inside in (("on", "move 1 300", "move 100 300"), ("off", "move 500 1", "move 500 20")):
            with self.subTest(sidebar=side):
                self.layout(side, hidden=False)
                self.browser.eval(WATCH)
                self.hide()
                self.grown(side, True, "hiding")
                self.bring_out(edge, inside)
                self.assertEqual(self.sizes(), [], "a look")
                self.hide(False)
                self.grown(side, False, "keeping them open")
                self.browser.open("/page")

    def test_a_pointer_left_at_the_edge_brings_nothing_out(self) -> None:
        self.pointer("move 1 300")
        self.hide()
        time.sleep(SETTLED)
        self.assertFalse(self.shown("New tab"), "the sidebar came straight back")
        # Away and back again, it does.
        self.pointer("move 700 400")
        self.bring_out()
        self.stays_out()

    def test_the_sidebar_comes_out_past_the_edge_too(self) -> None:
        self.hide()
        self.out(False)
        self.pointer("leave -12 300")
        self.out()
        self.stays_out()
        # Too far past it to have been meant.
        self.pointer("leave -90 300")
        self.out(False)
        self.pointer("leave -90 300")
        time.sleep(SETTLED)
        self.assertFalse(self.shown("New tab"))
        # The top of the window isn't the sidebar's edge.
        self.pointer("leave 500 -12")
        time.sleep(SETTLED)
        self.assertFalse(self.shown("New tab"))

    def test_keep_open_leaves_everything_where_it_is(self) -> None:
        self.hide()
        self.bring_out()
        before = self.frame("New tab")
        self.press("Keep open")
        self.wait(lambda: not self.hidden(), "the sidebar to be kept open")
        time.sleep(SETTLED)
        self.assertEqual(self.frame("New tab"), before)
        self.pointer("move 700 400")
        self.stays_out()
        self.assertFalse(self.shown("Keep open"))

    def test_a_popover_holds_the_sidebar(self) -> None:
        self.hide()
        self.bring_out()
        self.press("Downloads")
        self.pointer("move 700 400")
        self.stays_out()
        self.pointer("key escape")
        self.out(False)

    def test_a_tabs_card_holds_the_sidebar_and_leaves_with_it(self) -> None:
        self.hide()
        self.bring_out()
        x, y, width, height = self.frame("New tab")
        # The tab above New Tab is the page's own.
        self.pointer(f"move {x + width / 2} {y - height / 2}")
        x, y, width, height = self.frame("Copy link")
        self.pointer(f"move {x + width / 2} {y + height / 2}")
        self.stays_out()
        self.assertTrue(self.shown("Copy link"), "the card left from under the pointer")
        self.pointer("move 900 600")
        self.out(False)
        self.assertFalse(self.shown("Copy link"), "the card stayed over the page")

    def test_the_edge_drags_while_the_sidebar_is_out(self) -> None:
        self.hide()
        self.bring_out()
        x, _, width, _ = self.frame("Resize sidebar")
        grip = x + width / 2
        self.pointer(f"dragwait {grip} 300 {grip + 60} 300")
        self.wait(lambda: abs(self.frame("Resize sidebar")[0] - x - 60) < 2, "the sidebar to be wider")
        self.assertTrue(self.hidden(), "it is still only out for a moment")
        grip += 60
        self.pointer(f"dragwait {grip} 300 {grip - 60} 300")
        self.pointer("move 700 400")
        self.out(False)

    def test_the_top_tabs_come_out_and_leave(self) -> None:
        self.layout("off", hidden=True)
        self.assertFalse(self.shown("New tab"))
        self.bring_out("move 500 1", "move 500 20")
        self.stays_out()
        self.pointer("move 700 400")
        self.out(False)
        self.pointer("leave 500 -12")
        self.out()
        self.stays_out()

    def test_key_hints_leave_the_page_its_size(self) -> None:
        self.browser.eval(WATCH)
        self.browser.press("g")
        short = self.frame("Normal g")[3]
        self.wait(lambda: self.frame("Normal g")[3] > short, "the keys that can follow g")
        self.browser.press("g")
        self.wait(lambda: not self.shown("Normal g"), "the hints to go")
        self.assertEqual(self.sizes(), [])


class StillHiddenTabsTest(HiddenTabsTest):
    """The same with Reduce motion on: each move is at once."""

    moves = False
    preferences = {"merlin": {"shell": {"appearance": {"mode": "light", "accent": "graphite", "reduceMotion": True}}}}

    def test_motion_is_reduced(self) -> None:
        self.assertIs(self.browser.snapshot()["appearance"]["reduceMotion"], True)


if __name__ == "__main__":
    unittest.main()
