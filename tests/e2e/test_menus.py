"""Native pop-up menus: the More button's and a space's, as AppKit is
handed them (titles, symbols, ticks, disabled items, separators and
submenus), and the chosen item acted on.

background_app.m (MERLIN_E2E_POINTER) presses the buttons and stands in
for AppKit's menu tracking: it lists each menu as it pops up and chooses
the item a test picked, so no menu ever waits on the real pointer. Both
shells pop their menus with the same AppKit call.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from typing import Optional

from merlin_e2e import E2E_BUNDLE_ID, Merlin, MerlinTestCase, PageServer, wait_until

SPACES = [
    {"id": "home", "name": "Home", "icon": "house", "theme": None},
    {"id": "work", "name": "Work", "icon": "star", "theme": None},
]


def saved_order() -> Optional[list[str]]:
    read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.spaces"], capture_output=True, text=True)
    return [s["id"] for s in json.loads(read.stdout)] if read.returncode == 0 else None


class MenusTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences,
                                 shell_preferences={"spaces": json.dumps(SPACES), "sidebarWidth": "252"})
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

    def press(self, label: str) -> None:
        x, y, w, h = self.frame(label)
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def menu_from(self, label: str, pick: Optional[str] = None, *, secondary: bool = False) -> list[str]:
        """Presses the button and returns the menu it pops up, an item a line."""
        self.pointer("menu")
        if pick:
            self.pointer(f"pick {pick}")
        if secondary:
            x, y, w, h = self.frame(label)
            self.pointer(f"rightclick {x + w / 2} {y + h / 2}")
        else:
            self.press(label)

        def shown() -> str | None:
            answer = self.pointer("menu")
            return None if answer == "none" else answer
        return self.wait(shown, f"{label!r}'s menu").split("\n")

    def setUp(self) -> None:
        super().setUp()
        if self.pointer("menu") == "unknown":
            self.skipTest("this harness lists no menus")
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "sidebar", "the tabs in the sidebar")

    def test_a_header_switches_spaces_without_moving_the_address(self) -> None:
        x, y, w, h = self.frame("Space Home")
        address = self.frame("Address and search")
        self.assertEqual(self.pointer("find Switch to Work"), "none")
        self.assertGreaterEqual(x, 80, "the native window buttons have room")
        self.assertLessEqual(x, 90)
        self.assertGreater(w, 40)
        self.assertLess(w, 75, "only the title and chevron occupy the header")
        self.assertLessEqual(y + h, address[1])
        choices = self.menu_from("Space Home", pick="Work")
        self.assertIn("✓ Home [symbol]", choices)
        self.assertIn("Work [symbol]", choices)
        self.frame("Space Work")
        # The field's text region adapts to the page's lock and favicon.
        # Its vertical position and height must stay fixed.
        self.assertEqual(self.frame("Address and search")[1::2], address[1::2])
        choices = self.menu_from("Space Work", pick="Home")
        self.assertIn("✓ Work [symbol]", choices)
        self.assertIn("New Space… [symbol]", choices)
        self.assertIn("This Space [symbol]", choices)
        self.frame("Space Home")
        self.wait(lambda: self.frame("Address and search") == address, "the original address frame on Home")

    def test_a_space_menu_has_submenus_ticks_and_disabled_items(self) -> None:
        items = self.menu_from("Space Home", secondary=True)
        for line in ("Rename Space… [symbol]", "Change Icon [symbol]", "  ✓ House [symbol]", "  Star [symbol]",
                     "Colour [symbol]", "  ✓ Use Appearance’s Colour", "  Edit Gradient… [symbol]",
                     "Move Left (off) [symbol]", "Move Right [symbol]", "-", "Close Space",
                     "Delete Space… [symbol]"):
            self.assertIn(line, items)
        # A choice is acted on: Home moves after Work.
        self.menu_from("Space Home", secondary=True, pick="Move Right")
        self.wait(lambda: saved_order() == ["work", "home"], "Home to move right")
        self.assertIn("Move Right (off) [symbol]", self.menu_from("Space Home", secondary=True, pick="Move Left"))
        # Home first again, which is the order as seeded.
        self.wait(lambda: saved_order() in (None, ["home", "work"]), "Home to move back")

    def test_a_hold_on_back_and_forward_shows_history_without_navigating(self) -> None:
        first = self.browser.open("/icon-page?name=First")
        second = self.browser.open("/icon-page?name=Second")
        for label, item, source, target in (("Back", "First", second, first), ("Forward", "Second", first, second)):
            self.pointer("menu")
            x, y, w, h = self.frame(label)
            at = f"{x + w / 2} {y + h / 2}"
            self.pointer(f"drag {at} {at} 550")
            self.wait(lambda: item in self.pointer("menu"), f"{item} in the {label} menu")
            # Give an unintended navigation on mouse-up time to commit.
            time.sleep(0.35)
            self.assertEqual(self.browser.active_tab()["url"], source)
            self.press(label)
            self.wait(lambda: self.browser.active_tab()["url"] == target, f"a short press on {label} to navigate")

    def test_b_more_menu_lists_its_items_and_opens_the_choice(self) -> None:
        self.assertEqual(self.menu_from("More"),
                         ["Command Menu [symbol]", "Library [symbol]", "Settings… [symbol]", "-",
                          "Saved Spaces… [symbol]"])
        self.menu_from("More", pick="Settings…")
        self.wait(lambda: self.pointer("find Appearance") != "none", "Settings to open")


if __name__ == "__main__":
    unittest.main()
