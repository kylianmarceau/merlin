"""Settings › Appearance › Interface style: Classic or Glass, and the glass's
own rows, which only Glass shows.

Presses go to the window's real views through background_app.m
(MERLIN_E2E_POINTER), as in test_tab_strip. Liquid Glass needs macOS 26, so
before it Settings doesn't offer the style and the test is skipped.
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


@unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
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

    def test_interface_style_shows_the_glass_rows_only_with_glass(self) -> None:
        if self.pointer("key cmd-,") == "unknown":
            self.skipTest("the harness types keys only in the GPUI shell")
        self.press("Appearance")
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

    def test_voiceover_steps_the_transparency(self) -> None:
        if self.pointer("key cmd-,") == "unknown":
            self.skipTest("the harness types keys only in the GPUI shell")
        self.press("Appearance")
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
