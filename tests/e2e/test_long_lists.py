"""Hundreds of tabs: the sidebar and the strip draw only the tabs in view,
and as much again either side, so they stay smooth; scrolling brings the
rest in.

A row that isn't drawn has no accessible element, which is how the test
tells. Presses and scrolls go to the window's real views through
background_app.m (MERLIN_E2E_POINTER), as in test_tab_strip.
"""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

COUNT = 150


class LongListsTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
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

    def drawn(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def middle(self, label: str) -> tuple[float, float]:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        return x + w / 2, y + h / 2

    def setUp(self) -> None:
        super().setUp()
        if self.pointer("scroll 0 0 0") == "unknown":
            self.skipTest("the harness scrolls only in the GPUI shell")
        if len(self.browser.tabs()) < COUNT:
            for i in range(COUNT):
                self.browser.browserctl("open", url=self.server.url(f"/icon-page?name=Row{i:03}"), where="background")
            self.wait(lambda: sum(t["title"].startswith("Row") for t in self.browser.tabs()) == COUNT,
                      "the tabs to load", timeout=120)

    def layout(self, tabs: str) -> None:
        self.browser.command(f"vertical-tabs {'on' if tabs == 'sidebar' else 'off'}")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == tabs, f"the tabs in the {tabs}")

    def test_the_sidebar_draws_the_rows_in_view_and_scrolls_to_the_rest(self) -> None:
        self.layout("sidebar")
        self.wait(lambda: self.drawn("Row000"), "the first rows")
        self.assertFalse(self.drawn(f"Row{COUNT - 1:03}"))
        x, y = self.middle("Row000")

        def scrolled_to_the_end() -> bool:
            self.pointer(f"scroll {x} {y} -2000")
            return self.drawn(f"Row{COUNT - 1:03}")
        self.wait(scrolled_to_the_end, "the last row to scroll into view", timeout=20)
        self.assertFalse(self.drawn("Row000"))

    def test_the_strip_draws_the_tabs_in_view_and_scrolls_to_the_rest(self) -> None:
        self.layout("top")
        self.wait(lambda: self.drawn("Row000"), "the first tabs")
        self.assertFalse(self.drawn(f"Row{COUNT - 1:03}"))
        x, y = self.middle("Row000")

        def scrolled_to_the_end() -> bool:
            self.pointer(f"scroll {x} {y} 0 -3000")
            return self.drawn(f"Row{COUNT - 1:03}")
        self.wait(scrolled_to_the_end, "the last tab to scroll into view", timeout=20)
        self.assertFalse(self.drawn("Row000"))


if __name__ == "__main__":
    unittest.main()
