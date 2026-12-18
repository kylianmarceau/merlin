"""An installed extension: the extensions popover lists it, and running it opens
its own popup page in place, sized to that page.

The extension is unpacked from fixtures/extension and loaded with
--load-extension. Presses go to the window's real views through
background_app.m (MERLIN_E2E_POINTER), as in test_tab_strip.
"""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

EXTENSION = Path(__file__).resolve().parent / "fixtures" / "extension"
NAME = "Merlin Test Extension"


class ExtensionsTest(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        # Loaded from a copy beside the app's own temporary files: macOS asks
        # before an app reads the Documents folder, where a checkout often is,
        # and the test's app, in the background, never shows the question.
        extension = cls.pointer_dir / "extension"
        shutil.copytree(EXTENSION, extension)
        cls.extra_args = [f"--load-extension={extension}",
                          # Chromium otherwise ignores --load-extension in branded builds.
                          "--disable-features=DisableLoadExtensionCommandLineSwitch"]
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

    def press(self, label: str) -> None:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def test_running_an_extension_opens_its_popup_at_its_page_size(self) -> None:
        self.browser.open("/")
        self.press("Extensions")
        self.press(NAME)

        # Chromium reports load and auto-resize separately. Wait for both,
        # then check the rendered panel as well as the engine's dimensions.
        def loaded_popup():
            p = self.browser.snapshot().get("extensionPopup")
            if p and p["ready"] and (p["width"], p["height"]) != (25, 25):
                return p

        popup = self.wait(loaded_popup, "the extension's popup to load and report its content size")
        self.assertEqual(popup["name"], NAME)
        # The popup takes its page's own size, not the placeholder's.
        self.assertGreaterEqual(popup["width"], 240)
        self.assertGreaterEqual(popup["height"], 120)

        def page_visible() -> bool:
            frame = self.pointer(f"find {NAME}")
            if frame == "none":
                return False
            _, _, width, height = map(float, frame.split())
            return width >= 240 and height >= 120

        self.wait(page_visible, "the extension page to fit inside its panel")
        pages = [t["url"] for t in self.browser.cdp.call("Target.getTargets")["targetInfos"]]
        self.assertIn(f"chrome-extension://{popup['extensionId']}/popup.html", pages)
        self.press("Extensions")
        self.wait(lambda: not self.browser.snapshot().get("extensionPopup"), "the button to close the popup")
        self.wait(lambda: self.pointer(f"find {NAME}") == "none", "the popup to leave without reopening the list")


if __name__ == "__main__":
    unittest.main()
