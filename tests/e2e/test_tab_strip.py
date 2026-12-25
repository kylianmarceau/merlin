"""The tabs across the top under the pointer: what a press hits, and pop-ups that never stay behind.

Presses and hovers go to the window's real views through background_app.m
(MERLIN_E2E_POINTER): the hit test AppKit and React Native would make, posted
presses, and a pointer of the instance's own that the shell's hover check
follows, so enters and leaves arrive as they do from a real pointer.
"""

from __future__ import annotations

import shutil
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until


class TabStripPointerTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        # The commands' file, named to the instance through its environment.
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences)
        except BaseException:
            cls.server.close()
            shutil.rmtree(cls.pointer_dir, ignore_errors=True)
            raise

    @classmethod
    def tearDownClass(cls) -> None:
        super().tearDownClass()
        shutil.rmtree(cls.pointer_dir, ignore_errors=True)

    def pointer(self, command: str) -> str:
        result = Path(str(self.pointer_file) + ".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        wait_until(result.exists, message=f"the window to answer {command!r}")
        return result.read_text()

    def frame(self, label: str) -> tuple[float, float, float, float]:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        return x, y, w, h

    def open_tabs(self, *names: str) -> list[str]:
        """Tabs titled `names` after the first, which stays active; returns their accessible labels."""
        for name in names:
            self.browser.browserctl("open", url=self.server.url(f"/icon-page?name={name}"), where="background")
        # The overflow case starts many background renderers at once.
        self.wait(lambda: [t["title"] for t in self.browser.tabs()[1:]] == list(names),
                  "the tabs to load", timeout=max(10, len(names)))
        # A new tab glides open and the ones after it move along.
        places: list[str] = []

        def still() -> bool:
            places.append(self.pointer(f"find {names[-1]}"))
            return len(places) > 2 and places[-1] != "none" and len(set(places[-3:])) == 1

        self.wait(still, "the tabs to stop moving")
        return list(names)

    def setUp(self) -> None:
        super().setUp()
        if self.browser.snapshot()["modal"].get("tabLayout") != "top":
            self.browser.command("vertical-tabs off")
            self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "top", "the tabs to move to the top")

    def test_empty_strip_beside_and_above_the_tabs_moves_the_window(self) -> None:
        alpha, beta = self.open_tabs("Alpha", "Beta")
        first = self.browser.tabs()[0]["id"]
        ax, ay, aw, ah = self.frame(alpha)
        bx, by, bw, bh = self.frame(beta)
        px, py, pw, ph = self.frame("New tab")
        middle = ay + ah / 2
        self.assertEqual(self.pointer(f"probe {ax + aw / 2} {middle}"), f"label:{alpha}", "a tab takes its own presses")
        # The last tab's title is laid out far wider than the tab; its hidden
        # overflow took every press on the empty strip to its right.
        self.assertEqual(self.pointer(f"probe {px + pw + 60} {middle}"), "drag", "empty strip after the last tab")
        self.assertEqual(self.pointer(f"probe {(ax + aw + bx) / 2} {middle}"), "drag", "the gap between two tabs")
        # The strip above and below a tab's pill was the tab's.
        # The window's top few points are its frame's resize edge, as in any window.
        self.assertGreater(ay, 3, "the pill sits below the window's top edge")
        self.assertEqual(self.pointer(f"probe {ax + aw / 2} 3"), "drag", "the strip above a tab, under the resize edge")
        self.assertEqual(self.pointer(f"probe {bx + bw / 2} {by - 1}"), "drag", "just above a tab")
        self.assertEqual(self.pointer(f"probe {bx + bw / 2} {by + bh + 1}"), "drag", "just below a tab")
        # A real press after the last tab leaves the tabs alone.
        self.pointer(f"click {px + pw + 60} {middle}")
        time.sleep(0.5)
        self.assertEqual(self.browser.active_tab()["id"], first, "a press on the empty strip selects no tab")
        # A real press on a tab still selects it.
        self.pointer(f"click {bx + bw / 2} {middle}")
        self.wait(lambda: self.browser.active_tab()["title"] == beta, "a press on a tab to select it")

    def test_a_click_on_the_sidebar_edge_does_not_start_a_drag(self) -> None:
        if self.pointer("move -1 -1") == "unknown":
            self.skipTest("the harness moves the pointer only in the GPUI shell")
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "sidebar", "the sidebar")
        x, y, w, h = self.frame("Resize sidebar")
        x, y = x + w / 2, y + h / 2
        self.pointer(f"click {x} {y}")
        self.pointer(f"move {x + 80} {y}")
        self.pointer(f"move {x + 100} {y}")
        left, _, width, _ = self.frame("Resize sidebar")
        self.assertAlmostEqual(left + width / 2, x, delta=0.5)
        self.pointer("move -1 -1")

    def test_selecting_a_tab_reveals_its_whole_row_in_both_layouts(self) -> None:
        if self.pointer("move -1 -1") == "unknown":
            self.skipTest("the harness moves the pointer only in the GPUI shell")
        names = self.open_tabs(*(f"Overflow{i:02}" for i in range(25)))
        ids = {tab["title"]: tab["id"] for tab in self.browser.tabs()}

        for layout in ("top", "sidebar"):
            if layout == "sidebar":
                self.browser.command("vertical-tabs on")
                self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == layout, "the sidebar")
            for name in (names[-1], names[0]):
                with self.subTest(layout=layout, name=name):
                    self.assertTrue(self.browser.shell_call("tabs.activate", {"tabId": str(ids[name])})["ok"])
                    self.wait(lambda: self.browser.active_tab()["id"] == ids[name], "the selected tab")
                    self.frame(f"Close {name}")  # The selected row has rendered.
                    x, y, w, h = self.frame(name)
                    px, py, _, _ = self.frame("New tab")
                    if layout == "top":
                        self.assertGreater(x, 0)
                        self.assertLessEqual(x + w, px, "the tab ends before the new-tab button")
                    else:
                        self.assertGreater(y, 0)
                        self.assertLessEqual(y + h, py, "the row ends before the new-tab row")
                    self.assertEqual(self.pointer(f"probe {x + 12} {y + h / 2}"), f"label:{name}")

    def test_background_sidebar_close_does_not_activate_the_row(self) -> None:
        if self.pointer("move -1 -1") == "unknown":
            self.skipTest("the harness moves the pointer only in the GPUI shell")
        alpha, beta = self.open_tabs("Alpha", "Beta")
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "sidebar", "the sidebar")
        self.frame("Resize sidebar")  # The old strip can still expose Alpha until the next paint.
        x, y, w, h = self.frame(alpha)
        # Press the padding at the right of the row, just outside the X.
        self.pointer(f"click {x + w - 1} {y + h / 2}")
        self.wait(lambda: self.browser.active_tab()["title"] == alpha, "the whole highlighted row to select its tab")
        x, y, w, h = self.frame(beta)
        self.pointer(f"move {x + w / 2} {y + h / 2}")
        cx, cy, cw, ch = self.frame(f"Close {beta}")
        self.assertAlmostEqual(cy + ch / 2, y + h / 2, delta=0.5)
        self.assertLessEqual(cx + cw, x + w)
        self.pointer(f"click {cx + cw / 2} {cy + ch / 2}")
        self.wait(lambda: not any(tab["title"] == beta for tab in self.browser.tabs()), "only the background tab to close")
        self.assertEqual(self.browser.active_tab()["title"], alpha)
        self.pointer("move -1 -1")

    def texts(self) -> list[str]:
        return self.pointer("texts").split("\n")

    def test_a_tooltip_crossed_quickly_never_stays(self) -> None:
        self.frame("New tab")
        # Enter and leave before the button has been measured: the tooltip
        # used to open half a second later and stay until hovered again.
        self.assertEqual(self.pointer("hover New tab 0"), "ok")
        time.sleep(1.5)
        self.assertNotIn("New tab", self.texts(), "no tooltip after the pointer passed by")
        # Resting on it still shows it, and leaving takes it away.
        self.pointer("hover New tab 1500")
        self.wait(lambda: "New tab" in self.texts(), "the tooltip under a resting pointer")
        self.wait(lambda: "New tab" not in self.texts(), "the tooltip to go when the pointer leaves")

    def test_a_tab_card_crossed_quickly_never_stays(self) -> None:
        (gamma,) = self.open_tabs("Gamma")
        self.frame(gamma)
        def card() -> bool:  # the card shows the tab's address; the strip shows only titles
            return any("icon-page" in text for text in self.texts())
        self.pointer(f"hover {gamma} 0")
        time.sleep(1.5)
        self.assertFalse(card(), "no card after the pointer passed by")
        self.pointer(f"hover {gamma} 1500")
        self.wait(card, "the card under a resting pointer")
        self.wait(lambda: not card(), "the card to go when the pointer leaves")


if __name__ == "__main__":
    unittest.main()
