"""Settings › Appearance covers New Tab designs and the interface style.

Presses go to the window's real views through background_app.m
(MERLIN_E2E_POINTER), as in test_tab_strip. Only the Liquid Glass controls
need macOS 26.
"""

from __future__ import annotations

import platform
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from typing import Optional

from merlin_e2e import E2E_BUNDLE_ID, Merlin, MerlinTestCase, PageServer, wait_until


def liquid_glass() -> bool:
    return int(platform.mac_ver()[0].split(".")[0] or 0) >= 26


def saved(key: str) -> Optional[str]:
    read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, f"MerlinShell.{key}"], capture_output=True, text=True)
    return read.stdout.strip() if read.returncode == 0 else None


def saved_style() -> Optional[str]:
    return saved("interfaceStyle")


class AppearanceTest(MerlinTestCase):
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

    def shown(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def press(self, label: str) -> None:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def open_appearance(self) -> None:
        if self.pointer("key cmd-,") == "unknown":
            self.skipTest("the harness types keys only in the GPUI shell")
        self.press("Appearance")

    def test_new_tab_designs_save_the_choice_and_open_the_typed_address(self) -> None:
        self.assertIsNone(saved("newTabDesign"))
        field = "Search or enter an address"
        for label, value in (("Keycap", "keycap"), ("Merlin 98", "merlin98"), ("Signal", "signal"), ("Echo", None)):
            self.open_appearance()
            self.press(label)
            self.wait(lambda: saved("newTabDesign") == value, f"{label} to become the saved New Tab design")
            self.pointer("key escape")
            self.wait(lambda: not self.shown("Appearance"), "Settings to close")
            self.pointer("key cmd-t")
            self.wait(lambda: self.shown(field), f"{label}'s search field")
            self.assertFalse(self.shown("Suggestions"))
            if label == "Merlin 98":
                self.press("Close search")
                self.wait(lambda: self.shown("Open Merlin 98"), "the desktop shortcut")
            if label == "Echo":
                idle_y = self.pointer(f"find {field}").split()[1]
            path = f"/page?design={value or 'echo'}"
            url = self.server.url(path)
            self.pointer(f"type {url}")
            # Chromium offers both the address and a search for the text. Wait
            # for the complete address, since earlier results can still be drawn.
            address = self.wait(lambda: path in (row := self.pointer("selected Suggestions")) and row,
                                f"{label}'s address suggestion")
            self.assertFalse(self.shown("Jump to a tab or file"))
            self.pointer("key down")
            self.wait(lambda: self.pointer("selected Suggestions") == f"{url}, Search",
                      f"{label} to highlight the search")
            if label == "Keycap":
                # Choose the first key while the second result is selected.
                self.assertEqual(self.pointer("shortcut alt-1"), "ok")
            elif label == "Signal":
                self.press(address)
            else:
                self.pointer("key up")
                self.wait(lambda: self.pointer("selected Suggestions") == address,
                          f"{label} to highlight the address again")
                if label == "Echo":
                    self.assertEqual(self.pointer(f"find {field}").split()[1], idle_y)
                    self.pointer("key return")
                else:
                    self.press("Go")
            self.wait(lambda: self.browser.active_tab()["url"] == url, f"{label} to navigate to {url}")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_interface_style_shows_the_glass_rows_only_with_glass(self) -> None:
        self.open_appearance()
        # Glass is the default: its rows are there.
        self.wait(lambda: self.shown("Transparency"), "the Transparency row")
        self.assertTrue(self.shown("Tint glass with the space colour"))
        self.press("Classic")
        self.wait(lambda: saved_style() == "classic", "Classic to be saved")
        self.wait(lambda: not self.shown("Transparency"), "the glass rows to go")
        self.press("Glass")
        # Glass is the default, which is never written.
        self.wait(lambda: saved_style() in (None, "glass"), "Glass to be saved")
        self.wait(lambda: self.shown("Transparency"), "the glass rows to come back")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_voiceover_steps_the_transparency(self) -> None:
        self.open_appearance()
        self.wait(lambda: self.shown("Transparency"), "the Transparency row")
        # From the default, half: a step is a tenth.
        self.pointer("increment Transparency")
        self.wait(lambda: saved("glassTransparency") == "0.6", "a step up to be saved")
        self.pointer("decrement Transparency")
        # The default again, which is never written.
        self.wait(lambda: saved("glassTransparency") in (None, "0.5"), "a step down to be saved")
        self.pointer("decrement Transparency")
        self.wait(lambda: saved("glassTransparency") == "0.4", "another step down to be saved")


if __name__ == "__main__":
    unittest.main()
