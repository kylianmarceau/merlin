"""The space slide: two fingers sideways over the sidebar carry the space
with them, and past a quarter of its width the next one slides in; the
other way, the one before. The same over the tabs on top.

The swipe is a trackpad's phased scroll, posted to the window's real view
by background_app.m (MERLIN_E2E_POINTER). Which space shows is read from
the sidebar header or the strip’s chip.
"""

from __future__ import annotations

import json
import shutil
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

SPACES = [
    {"id": "home", "name": "Home", "icon": "house", "theme": None},
    {"id": "work", "name": "Work", "icon": "star", "theme": None},
]


class SpaceSlideTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences,
                                 shell_preferences={"spaces": json.dumps(SPACES)})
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

    def showing(self, name: str) -> bool:
        return self.pointer(f"find Space {name}") != "none"

    def swipe(self, x: float, y: float, scrolled: int) -> None:
        """A two-finger swipe there, scrolling `scrolled` points sideways in
        steps of at most 20. AppKit's deltas move the content: positive
        is the fingers going left, towards the next space."""
        self.pointer(f"scroll {x} {y} 0 0 began")
        left = scrolled
        while left:
            step = max(-20, min(20, left))
            self.pointer(f"scroll {x} {y} 0 {step} changed")
            left -= step
        self.pointer(f"scroll {x} {y} 0 0 ended")

    def test_a_swipe_slides_to_the_next_space_and_back(self) -> None:
        if self.pointer("scroll 0 0 0") == "unknown":
            self.skipTest("the harness swipes only in the GPUI shell")
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "sidebar", "the tabs in the sidebar")
        self.wait(lambda: self.showing("Home"), "Home in the sidebar header")
        # The Space picker now stays above the address and favourites.
        # Swipe over the tab list, using its New Tab row as the landmark.
        x, y, w, h = map(float, self.pointer("find New tab").split())
        x, y = x + w / 2, y + h / 2
        # Short of a quarter, it springs back.
        self.swipe(x, y, 10)
        time.sleep(1)
        self.assertTrue(self.showing("Home"))
        self.assertFalse(self.showing("Work"))
        self.swipe(x, y, 160)
        self.wait(lambda: self.showing("Work") and not self.showing("Home"), "Work to slide in")
        self.swipe(x, y, -160)
        self.wait(lambda: self.showing("Home") and not self.showing("Work"), "Home to slide back")


    def test_a_swipe_over_the_strip_slides_too(self) -> None:
        if self.pointer("scroll 0 0 0") == "unknown":
            self.skipTest("the harness swipes only in the GPUI shell")
        self.browser.command("vertical-tabs off")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "top", "the tabs on top")
        self.wait(lambda: self.showing("Home"), "Home's chip")
        x, y, w, h = (float(v) for v in self.pointer("find Space Home").split())
        # The strip is far wider than the sidebar, so a swipe as short as the
        # sidebar's would switch only by its speed, which this harness's
        # polled steps can't promise: go two fifths of the strip, which ends
        # at the chip's right edge.
        far = int((x + w) * 0.4)
        # Over the tabs, before the chip at the strip's end.
        x, y = x - 150, y + h / 2
        self.swipe(x, y, far)
        self.wait(lambda: self.showing("Work") and not self.showing("Home"), "Work to slide in")
        self.swipe(x, y, -far)
        self.wait(lambda: self.showing("Home") and not self.showing("Work"), "Home to slide back")


if __name__ == "__main__":
    unittest.main()
