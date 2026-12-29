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

    def test_extensions_follow_the_button_between_layouts(self) -> None:
        # Beside the tabs they have a list of their own; with the address in
        # the toolbar they are among the page's controls.
        for layout, button, row in (("sidebar", "Extensions", "Manage extensions"), ("top", "Page controls", "Get extensions")):
            self.layout(layout)
            def button_position() -> bool:
                frame = self.pointer(f"find {button}")
                return frame != "none" and (float(frame.split()[0]) < 500) == (layout == "sidebar")

            self.wait(button_position, f"{button} in the new layout")
            _, button_y, _, _ = map(float, self.pointer(f"find {button}").split())
            self.press(button)
            self.wait(lambda: self.drawn(row), f"the extensions in {layout}")
            x, y, _, _ = map(float, self.pointer(f"find {row}").split())
            if layout == "top":
                self.assertGreater(y, button_y)
                self.assertGreater(x, 500)
            else:
                self.assertLess(y, button_y)
                self.assertLess(x, 500)
            self.pointer("key escape")
            self.wait(lambda: not self.drawn(row), "the extensions to close")

    def test_toolbar_hides_on_scroll_and_returns_for_address_focus(self) -> None:
        self.layout("top")
        self.pointer("key cmd-,")
        self.press("Search Settings")
        self.pointer("type hide toolbar")
        label = "Hide toolbar while scrolling"
        self.wait(lambda: self.drawn(f"{label}, in Appearance"), "the matching Settings result")
        self.pointer("key return")
        self.wait(lambda: self.drawn(label), "the scroll preference")
        self.wait(lambda: 0 < float(self.pointer(f"find {label}").split()[1]) < 700, "the preference to scroll into view")
        self.press(label)
        self.wait(lambda: self.pointer(f"state {label}") == "1", "hide on scroll to turn on")
        self.press("Close Settings")
        self.wait(lambda: self.drawn("Reload"), "the toolbar before scrolling")
        self.browser.eval("document.body.style.height='8000px'; window.scrollTo(0,600)")
        self.wait(lambda: not self.drawn("Reload"), "scrolling down to hide the toolbar")
        self.pointer("key cmd-l")
        self.wait(lambda: self.drawn("Reload"), "Command-L to reveal navigation")
        self.pointer("key escape")
        self.browser.eval("window.scrollTo(0,0)")
        self.wait(lambda: self.drawn("Reload"), "scrolling up to reveal navigation")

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
        self.assertEqual(self.pointer("shortcut cmd-a"), "ok")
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
