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

    def test_space_colour_survives_switching_layouts_with_appearance_open(self) -> None:
        original = self.browser.snapshot()
        self.addCleanup(self.browser.shell_call, "appearance.set", original["appearance"])
        if original["modal"].get("tabLayout") == "top":
            self.addCleanup(self.browser.command, "vertical-tabs off")
            self.browser.command("vertical-tabs on")
        self.open_appearance()
        self.press("Dark")
        self.wait(lambda: self.browser.snapshot()["appearance"]["mode"] == "dark", "Dark mode")

        # The accessibility tree includes controls outside the viewport.
        def reveal(title: str, button: str) -> None:
            self.press("Search Settings")
            self.pointer(f"type {title.lower()}")
            self.wait(lambda: self.shown(f"{title}, in Appearance"), "the matching Settings result")
            self.pointer("key return")

            def visible() -> bool:
                frame = self.pointer(f"find {button}")
                if frame == "none":
                    return False
                header = float(self.pointer("find Close Settings").split()[1])
                return header + 40 < float(frame.split()[1]) < header + 420

            self.wait(visible, f"{title} to scroll into view")

        reveal("Space colour", "Ruby")
        self.press("Ruby")
        self.wait(lambda: self.browser.snapshot()["appearance"]["accent"] == "ruby", "the Ruby accent")
        reveal("Tab position", "Top")
        self.assertTrue(self.shown("Address bar"))
        self.press("Space")
        self.wait(lambda: saved("toolbarColor") == "workspace", "Space to colour the toolbar")
        self.press("Top")
        self.wait(lambda: self.browser.snapshot()["modal"]["tabLayout"] == "top", "tabs on top")
        self.wait(lambda: not self.shown("Address bar"), "top tabs to use the toolbar for the address")

        # An external layout change must be reflected even while the sheet
        # is open, without overwriting the user's theme or toolbar choice.
        self.browser.command("vertical-tabs on")
        self.wait(lambda: self.shown("Address bar"), "the sidebar address controls to return")
        appearance = self.browser.snapshot()["appearance"]
        self.assertEqual((appearance["mode"], appearance["accent"]), ("dark", "ruby"))
        self.assertEqual(saved("toolbarColor"), "workspace")
        self.press("Match")
        self.wait(lambda: saved("toolbarColor") in (None, "match"), "the default toolbar colour")
        self.press("Close Settings")
        self.wait(lambda: self.shown("Downloads"), "the sidebar to return")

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
        self.assertTrue(self.shown("Dropdown blur"))
        self.assertTrue(self.shown("Tint glass with the space colour"))
        self.press("Classic")
        self.wait(lambda: saved_style() == "classic", "Classic to be saved")
        self.wait(lambda: not self.shown("Transparency"), "the glass rows to go")
        self.assertFalse(self.shown("Dropdown blur"))
        self.press("Glass")
        # Glass is the default, which is never written.
        self.wait(lambda: saved_style() in (None, "glass"), "Glass to be saved")
        self.wait(lambda: self.shown("Transparency"), "the glass rows to come back")
        self.assertTrue(self.shown("Dropdown blur"))

    def check_dropdown(self, label: str, glass: bool, address: Optional[str] = None, blur: float = 0.8) -> None:
        self.wait(lambda: self.shown(label), f"{label} visible")

        def matches() -> bool:
            views = self.pointer("glass")
            if views == "reduced":
                return True
            backing = self.pointer("glass blur")
            if not glass or views == "none":
                return not glass and views == backing == "none"
            x, y, w, h = map(float, self.pointer(f"find {label}").split())
            # Both the body and its arrow have to be clear. A control
            # underneath the menu (the address bar, for example) does not count.
            plates = [tuple(map(float, view.split())) for view in views.splitlines()]
            for left, top, width, height, _, kind, _ in plates:
                if kind != 1 or width < w or height < h:
                    continue
                if not (left <= x + w / 2 <= left + width and top <= y + h / 2 <= top + height):
                    continue
                if address:
                    # The editor and results share one continuous plate. The
                    # sidebar may widen the editor while the list is open.
                    ax, ay, aw, ah = map(float, address.split())
                    if not (abs(top - ay) <= 1.5 and left <= ax and ax + aw <= left + width
                            and abs(top + height - y - h) <= 1.5):
                        continue
                    if sum(px <= ax + aw / 2 <= px + pw and py <= ay + ah / 2 <= py + ph
                           for px, py, pw, ph, *_ in plates) != 1:
                        continue
                elif not any(k == 1 and aw < width and ah < height and left <= ax <= left + width
                             and min(abs(ay + ah - top), abs(top + height - ay)) <= 1.5
                             for ax, ay, aw, ah, _, k, _ in plates):
                    continue
                if blur == 0:
                    return backing == "none"
                if backing == "none":
                    return False
                # The extra blur must cover the same bounds as the glass.
                frame = (left, top, width, height)
                effects = [tuple(map(float, view.split())) for view in backing.splitlines()]
                if any(abs(alpha - blur) < 0.01 and all(abs(a - b) <= 1 for a, b in zip(bounds, frame))
                       for *bounds, alpha in effects):
                    return True
            return False

        material = f"clear glass and {blur:.0%} blur" if glass else "solid fill"
        self.wait(matches, f"{label} with {material}")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_address_downloads_and_extensions_share_dropdown_glass(self) -> None:
        browser = self.browser
        layout = browser.snapshot()["modal"]["tabLayout"]
        self.addCleanup(browser.command, "vertical-tabs off" if layout == "top" else "vertical-tabs on")
        browser.open("/icon-page?name=Dropdowns")
        for style in ("Classic", "Glass"):
            self.open_appearance()
            self.press(style)
            self.wait(lambda: self.shown("Transparency") == (style == "Glass"), f"{style} applied")
            self.press("Close Settings")
            self.wait(lambda: not self.shown("Close Settings"), "the settings sheet to close")
            for side in ("on", "off"):
                browser.command("vertical-tabs " + side)
                self.wait(lambda: self.shown("Address and search") and
                          (float(self.pointer("find Address and search").split()[2]) < 400) == (side == "on"),
                          "the address field to reach its layout")
                original = self.pointer("find Address and search")
                for button, row in (("Downloads", "View all downloads"), ("Extensions", "Manage extensions")):
                    self.press(button)
                    self.check_dropdown(row, style == "Glass")
                    self.pointer("key escape")
                    self.wait(lambda: not self.shown(row), f"{button} to close")
                self.press("Address and search")
                url = self.server.url(f"/page?dropdown={side}")
                self.pointer(f"type {url}")
                self.check_dropdown("Suggestions", style == "Glass", address=original)
                if style == "Glass":
                    # In the sidebar this lands beyond the old field width.
                    # It must keep the editor active and the list open.
                    x, y, w, _ = map(float, self.pointer("find Suggestions").split())
                    self.pointer(f"click {x + w - 24} {y - 14}")
                    self.assertTrue(self.shown("Suggestions"))
                    self.pointer("type more")
                    self.wait(lambda: self.shown("Suggestions"), "the field to keep accepting text")
                self.pointer("key down")
                self.assertTrue(self.shown("Suggestions"))
                self.pointer("key escape")
                self.wait(lambda: not self.shown("Suggestions") and self.pointer("find Address and search") == original,
                          "the address field to return to its original bounds")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_dragging_the_glass_sliders_to_their_limits_and_resetting(self) -> None:
        self.open_appearance()
        for label, key, initial in (("Transparency", "glassTransparency", 50), ("Dropdown blur", "glassBlur", 80)):
            self.wait(lambda: self.shown(label), f"{label} visible")
            x, y, w, h = map(float, self.pointer(f"find {label}").split())
            cy = y + h / 2
            for start, end, expected in ((x + w / 2, x + 1, "0"), (x + h / 2, x + w - 1, "1")):
                self.assertEqual(self.pointer(f"dragwait {start} {cy} {end} {cy}"), "ok")
                self.wait(lambda: saved(key) == expected, f"{label} to reach {expected}")
            self.press(f"Reset {label} to {initial}%")
            self.wait(lambda: saved(key) is None, f"{label} to reset")
        self.press("Close Settings")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_dropdown_blur_changes_the_backing_independently_of_transparency(self) -> None:
        transparency = saved("glassTransparency")
        for action, steps, blur in (("decrement", 1, 0.7), ("decrement", 7, 0.0), ("increment", 8, 0.8)):
            self.open_appearance()
            self.wait(lambda: self.shown("Dropdown blur"), "the blur slider")
            for _ in range(steps):
                self.pointer(f"{action} Dropdown blur")
            self.wait(lambda: float(saved("glassBlur") or 0.8) == blur, f"{blur:.0%} blur to be saved")
            self.assertEqual(saved("glassTransparency"), transparency)
            self.press("Close Settings")
            self.wait(lambda: not self.shown("Close Settings"), "the sheet to close")
            self.press("Downloads")
            self.check_dropdown("View all downloads", True, blur=blur)
            self.pointer("key escape")
            self.wait(lambda: not self.shown("View all downloads"), "Downloads to close")

    def check_pin_material(self, label: str, style: str, active: bool) -> None:
        # A painted fallback can look similar and still leave a working
        # accessibility button. Verify the actual AppKit views underneath.
        self.pointer("move -1 -1")
        sidebar = label == "Inbox"
        x, y, w, h = map(float, self.pointer(f"find {label}").split())

        def matches() -> bool:
            views = self.pointer("glass")
            if views == "reduced":
                return True
            if style == "Classic" or views == "none":
                return style == "Classic" and views == "none"
            hits = []
            for view in views.splitlines():
                left, top, width, height, grouped, kind, interactive = map(float, view.split())
                if (left <= x + w / 2 <= left + width and top <= y + h / 2 <= top + height):
                    hits.append((grouped, kind, interactive))
            # The dock has one shared plate plus an inset on the selected pin.
            expected = 1 if sidebar else 1 + int(active)
            return len(hits) == expected and all(group == int(sidebar) and kind == 1 and enabled != 0
                                                 for group, kind, enabled in hits)

        self.wait(matches, f"{label} native material for {style}, selected={active}")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_tinted_glass_preserves_pin_selection_across_layouts(self) -> None:
        browser = self.browser
        original = browser.snapshot()
        self.addCleanup(browser.shell_call, "appearance.set", original["appearance"])
        self.addCleanup(browser.command, "vertical-tabs off" if original["modal"]["tabLayout"] == "top" else "vertical-tabs on")
        theme = {**original["appearance"], "mode": "dark", "accent": "ruby"}
        self.assertTrue(browser.shell_call("appearance.set", theme)["ok"])
        browser.open("/icon-page?name=Inbox")
        pin = browser.snapshot()["activeTabId"]
        self.assertTrue(browser.shell_call("tabs.pin", {"tabId": pin, "pinned": True})["ok"])
        self.assertTrue(browser.browserctl("open", url=self.server.url("/icon-page?name=Draft"), where="background")["ok"])
        self.wait(lambda: self.shown("Draft"), "the regular tab beside the pin")

        self.open_appearance()
        self.press("Tint glass with the space colour")
        self.wait(lambda: self.shown("Tint amount"), "the tint slider")
        self.pointer("decrement Tint amount")
        self.wait(lambda: saved("glassTintAmount") == "0.7", "a custom tint amount")

        # Classic hides the tint control. Switching back must restore its value.
        for style in ("Classic", "Glass"):
            self.press(style)
            self.wait(lambda: self.shown("Tint amount") == (style == "Glass"), f"{style} controls")
            self.press("Close Settings")
            self.wait(lambda: not self.shown("Close Settings"), "the settings sheet to close")
            for layout, label in (("on", "Inbox"), ("off", "Pinned: Inbox")):
                browser.command(f"vertical-tabs {layout}")
                self.wait(lambda: self.shown(label), f"{label} in {style}")
                self.assertEqual(browser.snapshot()["activeTabId"], pin)
                self.check_pin_material(label, style, True)
                self.press("Draft")
                self.wait(lambda: browser.active_tab()["title"] == "Draft", "the regular tab to activate")
                self.check_pin_material(label, style, False)
                self.press(label)
                self.wait(lambda: browser.snapshot()["activeTabId"] == pin, "the original pin to activate")
                self.assertEqual(browser.snapshot()["appearance"], theme)
                self.assertEqual(saved_style() or "glass", style.lower())
                self.assertEqual(saved("glassTintWithTheme"), "on")
                self.assertEqual(saved("glassTintAmount"), "0.7")
            self.open_appearance()

        self.wait(lambda: self.shown("Tint amount"), "Glass to retain the tint switch")
        self.pointer("increment Tint amount")
        self.wait(lambda: saved("glassTintAmount") in (None, "0.8"), "the slider to step from the retained amount")
        self.press("Tint glass with the space colour")
        self.wait(lambda: not self.shown("Tint amount"), "the default tint setting")
        self.press("Close Settings")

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
