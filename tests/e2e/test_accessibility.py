"""VoiceOver names every control: in both tab layouts, a pop-over, each
Settings section, the Library and a private window, no button, switch,
field or slider is left with neither a label nor text of its own. Behind
an open sheet, the window is hidden from it.

The harness walks the GPUI shell's accessibility tree, as VoiceOver reads
it (background_app.m's `unlabelled`, through MERLIN_E2E_POINTER).
"""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

SETTINGS = ("General", "Appearance", "Privacy", "Blocking", "Performance", "Extensions", "Keys", "Config File", "About", "Spaces")


class AccessibilityTest(MerlinTestCase):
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

    def press(self, label: str) -> None:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def drawn(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def assert_all_named(self, where: str) -> None:
        self.assertEqual(self.pointer("unlabelled"), "none", f"controls without a name in {where}")

    def setUp(self) -> None:
        super().setUp()
        if self.pointer("unlabelled") == "unknown":
            self.skipTest("the harness reads only the GPUI shell's accessibility tree")
        self.browser.open("/")
        for name in ("Alpha", "Beta"):
            self.browser.browserctl("open", url=self.server.url(f"/icon-page?name={name}"), where="background")
        self.wait(lambda: self.drawn("Beta"), "the tabs")

    def layout(self, tabs: str) -> None:
        self.browser.command(f"vertical-tabs {'on' if tabs == 'sidebar' else 'off'}")
        self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == tabs, f"the tabs in the {tabs}")

    def test_every_control_has_a_name(self) -> None:
        for tabs in ("top", "sidebar"):
            self.layout(tabs)
            self.wait(lambda: self.drawn("Beta"), f"the tabs in the {tabs}")
            self.assert_all_named(f"the window with the tabs in the {tabs}")
        self.press("Downloads")
        self.wait(lambda: self.drawn("View all downloads"), "the downloads pop-over")
        self.assert_all_named("the downloads pop-over")
        self.press("Downloads")
        self.wait(lambda: not self.drawn("View all downloads"), "the pop-over to close")
        self.pointer("key cmd-,")
        # Behind the sheet the window is hidden from VoiceOver, as behind a modal.
        self.wait(lambda: not self.drawn("Reload"), "the toolbar to leave the accessibility tree")
        for section in SETTINGS:
            self.press(section)
            self.assert_all_named(f"Settings › {section}")
        self.pointer("key escape")
        self.pointer("key cmd-y")
        self.wait(lambda: self.drawn("History"), "the Library")
        self.assert_all_named("the Library")
        self.pointer("key escape")

    def test_settings_link_reveals_the_new_tab(self) -> None:
        self.pointer("key cmd-,")
        self.press("Privacy")
        self.press("Saved passwords")
        self.wait(lambda: self.browser.active_tab()["url"].endswith("://password-manager/passwords"),
                  "the password manager tab")
        self.wait(lambda: not self.drawn("Search Settings") and self.drawn("Address and search"),
                  "the new tab to be visible without dismissing Settings manually")

    def test_settings_search_reveals_its_row_and_back_restores_the_query(self) -> None:
        self.pointer("key cmd-,")
        self.wait(lambda: self.drawn("Search Settings"), "Settings to open")
        self.press("Search Settings")
        self.pointer("type hide toolbar")
        title = "Hide toolbar while scrolling"
        result = f"{title}, in Appearance"
        self.wait(lambda: self.drawn(result), "the matching Settings result")
        self.pointer("key return")

        # Offscreen controls are in the tree too. The selected row must move
        # under the header, where it is visible and can actually be clicked.
        def revealed() -> bool:
            frame = self.pointer(f"find {title}")
            if frame == "none":
                return False
            _, top, _, height = map(float, frame.split())
            _, header, _, _ = map(float, self.pointer("find Close Settings").split())
            return header + 40 < top < top + height < header + 400

        self.wait(revealed, "the matching row to scroll into view")
        self.press("Back")
        self.wait(lambda: self.drawn(result), "Back to restore search results")
        self.press("Search Settings")
        self.pointer("key cmd-a")
        self.pointer("key backspace")
        self.wait(lambda: self.drawn("Reduce motion"), "clearing the restored text to return to Appearance")
        self.press("Close Settings")
        self.wait(lambda: not self.drawn("Search Settings"), "Settings to close")

    def test_a_private_window_names_every_control(self) -> None:
        self.browser.open_private_window(self.server.url("/"))
        self.addCleanup(self.browser.close_private_windows)
        self.wait(lambda: self.drawn("Address and search"), "the private window")
        self.assert_all_named("a private window")


if __name__ == "__main__":
    unittest.main()
