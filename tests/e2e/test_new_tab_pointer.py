"""The pointer over a new tab page with its motion playing.

The page moves only in the window in front, which a test's never is, so every
other module sees it still. Here background_app.m's `front` has the instance
take itself for the app in front, as it is for whoever uses it. Echo's tulip
leans to the pointer only then, and a mouse move over the falcon before it
ended the browser from 0.6.2 to 0.6.18.
"""

from __future__ import annotations

import subprocess
import unittest
from typing import Optional

from merlin_e2e import E2E_BUNDLE_ID
from test_shortcuts import WindowKeysCase

FIELD = "Search or enter an address"


def saved_design() -> Optional[str]:
    read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.newTabDesign"], capture_output=True, text=True)
    return read.stdout.strip() if read.returncode == 0 else None


class NewTabPointerTest(WindowKeysCase):
    def built(self) -> dict[str, tuple[int, int]]:
        """How often each window's interface has been built, and has failed."""
        windows = self.browser.shell_call("test.shell", {"action": "state"})["result"]["windows"]
        return {id: (window["ready"], window["failures"]) for id, window in windows.items()}

    def field(self) -> tuple[float, float, float]:
        """The search field's middle, its top and its bottom."""
        x, y, w, h = map(float, self.pointer(f"find {FIELD}").split())
        return x + w / 2, y, y + h

    def cross(self, design: str, value: Optional[str]) -> None:
        self.pointer("key cmd-,")
        self.wait(lambda: self.drawn("Search Settings"), "Settings to open")
        # Found by searching, which brings its row into view.
        self.click("Search Settings")
        self.pointer("type new tab design")
        self.wait(lambda: self.drawn("New Tab design, in Appearance"), "the setting to be found")
        self.pointer("key return")
        places = ["", "none"]
        self.wait(lambda: places.append(self.pointer(f"find {design}")) or places[-1] == places[-2] != "none",
                  f"the {design} design to rest in view")
        self.click(design)
        self.wait(lambda: saved_design() == value, f"{design} to become the saved New Tab design")
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Search Settings"), "Settings to close")
        self.pointer("key cmd-t")
        self.wait(lambda: self.drawn(FIELD), f"{design}'s search field")
        middle, _, bottom = self.field()
        for down in range(60, int(bottom) + 60, 20):
            for across in (-40, 0, 40):
                self.pointer(f"move {middle + across} {down}")
        self.assertTrue(self.browser.browserctl("ping").get("ok"), f"Merlin to carry on over {design}")

    def test_the_pointer_can_cross_every_design(self) -> None:
        self.pointer("front")
        built = self.built()
        for design, value in (("Keycap", "keycap"), ("Merlin 98", "merlin98"), ("Signal", "signal"), ("Echo", None)):
            self.cross(design, value)
        # Pressing the tulip puts the caret in the field it comes out of.
        middle, top, _ = self.field()
        for up in range(16, 116, 20):
            self.pointer(f"click {middle} {top - up}")
        url = self.server.url("/page?from-the-tulip")
        self.pointer(f"type {url}")
        self.wait(lambda: "/page?from-the-tulip" in self.pointer("selected Suggestions"), "the address to be typed")
        self.pointer("key return")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the address to open")
        self.assertEqual(self.built(), built, "the interface never to have failed or been built again")


if __name__ == "__main__":
    unittest.main()
