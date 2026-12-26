"""The panel a Space's colours are mixed in: opened from a new tab page's
palette button or the space's menu, every control of it, and Undo.

background_app.m (MERLIN_E2E_POINTER) presses and drags in the window's
real view. What the space wears is read back from what Merlin saved.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from typing import Optional

from merlin_e2e import E2E_BUNDLE_ID, Merlin, MerlinTestCase, PageServer, wait_until

WORN = {"stops": ["#4691C3", "#C07A98", "#E3AC38"], "angle": 135, "intensity": 0.6, "noise": 0, "texture": "grain",
        "translucency": 0}
SPACES = [
    {"id": "home", "name": "Home", "icon": "house", "theme": WORN},
    {"id": "work", "name": "Work", "icon": "star", "theme": None},
]


def saved(key: str) -> Optional[str]:
    read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, f"MerlinShell.{key}"], capture_output=True, text=True)
    return read.stdout.strip() if read.returncode == 0 else None


def worn(space: int = 0) -> Optional[dict]:
    return json.loads(saved("spaces") or "[]")[space]["theme"]


class SpaceColoursTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences,
                                 shell_preferences={"spaces": json.dumps(SPACES), "coloursMet": "off"})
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

    def there(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def frame(self, label: str) -> tuple[float, float, float, float]:
        """Where the control is, once it has stopped moving."""
        last = [""]

        def still() -> Optional[str]:
            answer, before = self.pointer(f"find {label}"), last[0]
            last[0] = answer
            return answer if answer != "none" and answer == before else None
        x, y, w, h = (float(v) for v in self.wait(still, f"{label!r} to be drawn").split())
        return x, y, w, h

    def press(self, label: str) -> None:
        x, y, w, h = self.frame(label)
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def changed(self, before: dict, what: str) -> dict:
        self.wait(lambda: worn() != before, what)
        return worn()

    def open_panel(self) -> None:
        self.browser.command("space go Home")
        self.browser.open("/colours")
        self.pointer("key cmd-t")
        self.press("Space colours")
        self.frame("Shuffle colours")

    def close_panel(self) -> None:
        self.pointer("key escape")
        self.wait(lambda: not self.there("Shuffle colours"), "the panel to close")

    def setUp(self) -> None:
        super().setUp()
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "sidebar", "the tabs in the sidebar")

    def test_every_control_changes_the_space_and_undo_takes_it_back(self) -> None:
        self.open_panel()
        self.addCleanup(self.close_panel)
        first = worn()

        self.press("Kingfisher")
        bird = self.changed(first, "the blend")
        self.assertEqual(len(bird["stops"]), 3)
        # Its colours, not how strongly the space wears them.
        self.assertEqual(bird["intensity"], first["intensity"])

        x, y, w, h = self.frame("First colour")
        x, y = x + w / 2, y + h / 2
        self.pointer(f"dragwait {x} {y} {x - 40} {y + 50}")
        dragged = self.changed(bird, "the colour carried over the wheel")
        self.assertNotEqual(dragged["stops"][0], bird["stops"][0])
        # One drag is one change, by the keys or by the button.
        self.pointer("shortcut cmd-z")
        self.wait(lambda: worn() == bird, "⌘Z to put the colour back")
        self.press("Undo")
        self.wait(lambda: worn() == first, "Undo to take the blend off")

        self.press("Remove a colour")
        self.wait(lambda: len(worn()["stops"]) == 2, "two colours")
        self.press("Remove a colour")
        self.wait(lambda: len(worn()["stops"]) == 1, "one colour")
        self.press("Add a colour")
        self.wait(lambda: len(worn()["stops"]) == 2, "two colours again")

        for label, key in (("Strength", "intensity"), ("Grain", "noise")):
            before = worn()
            x, y, w, h = self.frame(label)
            self.pointer(f"dragwait {x + w * 0.3} {y + h / 2} {x + w * 0.9} {y + h / 2}")
            self.assertGreater(self.changed(before, label)[key], 0.7)

        before = worn()
        x, y, w, h = self.frame("Direction")
        self.pointer(f"dragwait {x + w - 4} {y + h / 2} {x + w / 2} {y + h - 4}")
        self.assertNotEqual(self.changed(before, "the dial")["angle"], before["angle"])

        before = worn()
        self.press("Shuffle colours")
        self.assertNotEqual(self.changed(before, "the shuffle")["stops"], before["stops"])
        self.assertIsNone(worn(1), "Work keeps its own")

    def test_a_space_is_mixed_from_its_menu_over_any_page(self) -> None:
        self.browser.command("space go Home")
        self.browser.open("/colours")
        self.pointer("pick Home colours…")
        x, y, w, h = self.frame("Space Home")
        self.pointer(f"rightclick {x + w / 2} {y + h / 2}")
        self.frame("Shuffle colours")
        # Someone who has been here isn't shown it again by a new tab.
        self.assertEqual(saved("coloursMet"), "on")
        self.assertEqual(self.pointer("unlabelled"), "none")
        self.close_panel()

    def test_the_tabs_move_to_the_top_and_back_with_the_panel_open(self) -> None:
        self.open_panel()
        self.addCleanup(self.close_panel)
        for label, layout in (("Top", "top"), ("Sidebar", "sidebar")):
            self.press(label)
            self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == layout, f"the tabs in the {layout}")
            self.frame("Shuffle colours")


if __name__ == "__main__":
    unittest.main()
