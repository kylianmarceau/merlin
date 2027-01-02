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
from typing import NamedTuple, Optional

from merlin_e2e import E2E_BUNDLE_ID, Merlin, MerlinTestCase, PageServer, wait_until


def liquid_glass() -> bool:
    return int(platform.mac_ver()[0].split(".")[0] or 0) >= 26


def saved(key: str) -> Optional[str]:
    read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, f"MerlinShell.{key}"], capture_output=True, text=True)
    return read.stdout.strip() if read.returncode == 0 else None


def saved_style() -> Optional[str]:
    return saved("interfaceStyle")


class Plate(NamedTuple):
    """One of the window's glass views, as background_app.m reports it."""

    x: float
    y: float
    width: float
    height: float
    grouped: float
    # 0 is regular glass, 1 clear.
    style: float
    interactive: float
    # How much colour it holds, 0 to 1.
    tint: float

    def holds(self, x: float, y: float) -> bool:
        return self.x <= x <= self.x + self.width and self.y <= y <= self.y + self.height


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

    def reveal(self, title: str, button: str) -> None:
        """Scrolls to `button` in the row `title` by searching for it: the
        accessibility tree includes controls outside the viewport."""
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

    def test_space_colour_survives_switching_layouts_with_appearance_open(self) -> None:
        original = self.browser.snapshot()
        self.addCleanup(self.browser.shell_call, "appearance.set", original["appearance"])
        if original["modal"].get("tabLayout") == "top":
            self.addCleanup(self.browser.command, "vertical-tabs off")
            self.browser.command("vertical-tabs on")
        self.open_appearance()
        self.press("Dark")
        self.wait(lambda: self.browser.snapshot()["appearance"]["mode"] == "dark", "Dark mode")

        self.reveal("Space colour", "Red")
        self.press("Red")
        self.wait(lambda: self.browser.snapshot()["appearance"]["accent"] == "ruby", "the red accent")
        self.assertTrue(self.shown("Address bar"))
        self.reveal("Site colour", "Space")
        self.press("Space")
        self.wait(lambda: saved("toolbarColor") == "workspace", "Space to colour the toolbar")
        # The two places for tabs are pictures, next to the interface style.
        self.reveal("Tab position", "Top")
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
        self.reveal("Site colour", "Match")
        self.press("Match")
        self.wait(lambda: saved("toolbarColor") in (None, "match"), "the default toolbar colour")
        self.press("Close Settings")
        self.wait(lambda: self.shown("Downloads"), "the sidebar to return")

    def test_new_tab_designs_save_the_choice_and_open_the_typed_address(self) -> None:
        self.assertIsNone(saved("newTabDesign"))
        field = "Search or enter an address"
        for label, value in (("Keycap", "keycap"), ("Merlin 98", "merlin98"), ("Signal", "signal"), ("Echo", None)):
            self.open_appearance()
            self.reveal("New Tab design", label)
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
            # Echo's rows are the address panel's, where the icon says it.
            search = url if label == "Echo" else f"{url}, Search"
            self.wait(lambda: self.pointer("selected Suggestions") == search, f"{label} to highlight the search")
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
        # Glass is the default: its rows are there. Each panel's strength is
        # its own, so the tint is all there is to set.
        tint = "Tint glass with the space colour"
        self.wait(lambda: self.shown(tint), "the tint switch")
        for gone in ("Transparency", "Dropdown blur"):
            self.assertFalse(self.shown(gone))
        self.press("Classic")
        self.wait(lambda: saved_style() == "classic", "Classic to be saved")
        self.wait(lambda: not self.shown(tint), "the tint switch to go")
        self.press("Glass")
        # Glass is the default, which is never written.
        self.wait(lambda: saved_style() in (None, "glass"), "Glass to be saved")
        self.wait(lambda: self.shown(tint), "the tint switch to come back")

    def plates(self) -> Optional[list[Plate]]:
        """The window's glass views, or None while macOS suppresses glass."""
        views = self.pointer("glass")
        if views == "reduced":
            return None
        # One material per panel: nothing else is ever blurred behind it.
        self.assertEqual(self.pointer("glass blur"), "none")
        return [] if views == "none" else [Plate(*map(float, view.split())) for view in views.splitlines()]

    def check_panel(self, label: str, strength: Optional[float], arrow: bool = False, address: Optional[str] = None) -> None:
        """`label` sits on one regular glass plate holding `strength` of
        colour, or with None on a painted panel in a window without glass."""
        self.wait(lambda: self.shown(label), f"{label} visible")

        def matches() -> bool:
            plates = self.plates()
            if plates is None:
                return True
            if strength is None:
                return not plates
            x, y, w, h = map(float, self.pointer(f"find {label}").split())
            alike = [plate for plate in plates if plate.style == 0 and abs(plate.tint - strength) < 0.011]
            under = [plate for plate in alike if plate.width >= w and plate.height >= h and plate.holds(x + w / 2, y + h / 2)]
            if len(under) != 1:
                return False
            panel = under[0]
            if address:
                # The field opens into one continuous plate with room round
                # it, which ends where its list does.
                ax, ay, aw, ah = map(float, address.split())
                return (panel.y < ay and panel.x < ax and ax + aw < panel.x + panel.width
                        and abs(panel.y + panel.height - y - h) <= 1.5
                        and sum(plate.holds(ax + aw / 2, ay + ah / 2) for plate in plates) == 1)
            # Its arrow is cut from the same glass.
            return not arrow or any(tip.width < panel.width and tip.height < panel.height
                                    and panel.x <= tip.x <= panel.x + panel.width
                                    and min(abs(tip.y + tip.height - panel.y), abs(panel.y + panel.height - tip.y)) <= 1.5
                                    for tip in alike)

        self.wait(matches, f"{label} on {'a painted panel' if strength is None else f'glass at {strength:.0%}'}")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_address_downloads_and_extensions_sit_on_one_plate_each(self) -> None:
        browser = self.browser
        layout = browser.snapshot()["modal"]["tabLayout"]
        self.addCleanup(browser.command, "vertical-tabs off" if layout == "top" else "vertical-tabs on")
        browser.open("/icon-page?name=Dropdowns")
        for style in ("Classic", "Glass"):
            self.open_appearance()
            self.press(style)
            self.wait(lambda: self.shown("Tint glass with the space colour") == (style == "Glass"), f"{style} applied")
            self.press("Close Settings")
            self.wait(lambda: not self.shown("Close Settings"), "the settings sheet to close")
            for side in ("on", "off"):
                browser.command("vertical-tabs " + side)
                self.wait(lambda: self.shown("Address and search") and
                          (float(self.pointer("find Address and search").split()[2]) < 400) == (side == "on"),
                          "the address field to reach its layout")
                original = self.pointer("find Address and search")
                # With the address in the toolbar, the extensions are among the
                # page's controls. That panel and the downloads pour out of
                # their button and have no arrow.
                extensions = ("Extensions", "Manage extensions") if side == "on" else ("Page controls", "Get extensions")
                for button, row in (("Downloads", "View all downloads"), extensions):
                    self.press(button)
                    self.check_panel(row, 0.65 if style == "Glass" else None, arrow=button == "Extensions")
                    self.pointer("key escape")
                    self.wait(lambda: not self.shown(row), f"{button} to close")
                self.press("Address and search")
                url = self.server.url(f"/page?dropdown={side}")
                self.pointer(f"type {url}")
                self.check_panel("Suggestions", 0.70 if style == "Glass" else None, address=original)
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
    def test_the_find_bar_dialogs_and_messages_keep_their_own_strength(self) -> None:
        browser = self.browser
        browser.open("/page?glass=roles")
        browser.command("find")
        self.check_panel("Find in page", 0.70)
        self.pointer("key escape")
        self.wait(lambda: not self.shown("Find in page"), "the find bar to close")
        # A dialog holds no colour: the dimmed page shows through it.
        browser.eval("setTimeout(() => alert('Saved'))")
        browser.prompt()
        self.check_panel("OK", 0.0)
        self.assertTrue(browser.answer_prompt("accept").get("ok"))
        self.wait(lambda: not self.shown("OK"), "the dialog to close")

    @unittest.skipUnless(liquid_glass(), "Liquid Glass needs macOS 26")
    def test_dragging_the_tint_slider_to_its_limits(self) -> None:
        self.open_appearance()
        self.press("Tint glass with the space colour")
        label, key = "Tint amount", "glassTintAmount"
        self.wait(lambda: self.shown(label), f"{label} visible")
        places = [""]
        self.wait(lambda: places.append(self.pointer(f"find {label}")) or places[-1] == places[-2], "the slider to unfold", 5)
        x, y, w, h = map(float, places[-1].split())
        cy = y + h / 2
        for start, end, expected in ((x + w / 2, x + 1, "0"), (x + h / 2, x + w - 1, "1")):
            self.assertEqual(self.pointer(f"dragwait {start} {cy} {end} {cy}"), "ok")
            self.wait(lambda: saved(key) == expected, f"{label} to reach {expected}")
        # From the end a step down is a twentieth, and at the default nothing is written.
        for expected in ("0.95", "0.9", "0.85", None):
            self.pointer(f"decrement {label}")
            self.wait(lambda: saved(key) == expected, f"a step down to {expected or 'the default'}")
        self.press("Tint glass with the space colour")
        self.wait(lambda: not self.shown(label), "the tint to be off again")
        self.press("Close Settings")

    def check_pin_material(self, label: str, style: str, active: bool) -> None:
        # A painted fallback can look similar and still leave a working
        # accessibility button. Verify the actual AppKit views underneath.
        self.pointer("move -1 -1")
        sidebar = label == "Inbox"
        x, y, w, h = map(float, self.pointer(f"find {label}").split())

        def matches() -> bool:
            plates = self.plates()
            if plates is None:
                return True
            if style == "Classic":
                return not plates
            under = [plate for plate in plates if plate.holds(x + w / 2, y + h / 2)]
            # A tile in the sidebar has its own plate. The top strip's pins
            # share one, with another on the pin that is selected.
            return len(under) == (1 if sidebar else 1 + int(active)) and all(
                plate.grouped == int(sidebar) and plate.style == 1 and plate.interactive != 0 for plate in under)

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
        self.wait(lambda: saved("glassTintAmount") == "0.75", "a custom tint amount")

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
                self.assertEqual(saved("glassTintAmount"), "0.75")
            self.open_appearance()

        self.wait(lambda: self.shown("Tint amount"), "Glass to retain the tint switch")
        self.pointer("increment Tint amount")
        self.wait(lambda: saved("glassTintAmount") is None, "the slider to step from the retained amount")
        self.press("Tint glass with the space colour")
        self.wait(lambda: not self.shown("Tint amount"), "the default tint setting")
        self.press("Close Settings")


if __name__ == "__main__":
    unittest.main()
