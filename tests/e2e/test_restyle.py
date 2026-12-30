"""Restyling a site from the page controls: the page follows each change, the
site keeps it, no other site has it, and it can all be undone.
"""

from __future__ import annotations

import time
import unittest

from test_page_controls import PageControlsCase
from test_shortcuts import WindowKeysCase


class RestyleTest(PageControlsCase):
    def restyle(self) -> None:
        self.open()
        self.click("Restyle")
        self.wait(lambda: self.drawn("Start over"), "the panel to turn")

    def body(self, name: str) -> str:
        return self.browser.eval(f"getComputedStyle(document.body).{name}")

    def look(self) -> dict:
        return self.tab().get("look") or {}

    def bright(self) -> bool:
        """Whether the page's text is light, as on a dark page."""
        return sum(int(part) for part in self.body("color")[4:-1].split(",")[:3]) > 382

    def test_a_dark_page_stays_dark_and_is_this_sites_alone(self) -> None:
        self.assertFalse(self.bright())
        self.restyle()
        self.click("Dark page")
        self.wait(self.bright, "the page to go dark")
        self.close()
        self.browser.command("reload")
        time.sleep(0.5)
        self.wait(lambda: self.browser.eval("document.readyState") == "complete", "the page again")
        self.assertTrue(self.bright(), "a reload lost it")
        self.browser.open("/page", "elsewhere.localhost")
        self.assertFalse(self.bright(), "another site has it")

    def test_font_and_text_size_and_start_over(self) -> None:
        font, size = self.body("fontFamily"), float(self.body("fontSize")[:-2])
        self.restyle()
        self.click("Rounded")
        self.wait(lambda: self.body("fontFamily").startswith("-merlin-rounded"), "the font")
        self.click("Bigger text")
        self.wait(lambda: abs(float(self.body("fontSize")[:-2]) - size * 1.1) < 0.2, "bigger text")
        self.assertEqual(self.look().get("size"), 110)
        self.click("Start over")
        self.wait(lambda: self.body("fontFamily") == font and not self.look(), "the site as it was")
        self.click("Undo")
        self.wait(lambda: self.look().get("size") == 110, "Undo to bring the style back")

    def test_a_colour_and_the_switch_for_all_of_it(self) -> None:
        self.restyle()
        self.click("Moss")
        self.wait(lambda: self.look().get("colour"), "the colour")
        self.wait(lambda: self.drawn("How much colour"), "how much of it")
        self.click("Use this style")
        self.wait(lambda: self.look().get("off"), "the style to be off")
        self.assertTrue(self.look().get("colour"), "it is kept for later")

    def test_the_dark_switch_turns_a_style_that_was_off_on_and_dark(self) -> None:
        self.restyle()
        self.click("Dark page")
        self.wait(self.bright, "the page to go dark")
        self.click("Use this style")
        self.wait(lambda: not self.bright(), "the style to be off")
        self.click("Dark page")
        self.wait(self.bright, "one press to bring it back dark")


class SidebarRestyleTest(WindowKeysCase):
    """With the address in the sidebar, as a new Merlin has it."""

    def test_the_sites_panel_leads_to_restyle(self) -> None:
        self.browser.open("/page", "sidebar.localhost")
        self.click("Connection is not secure. Show site controls")
        self.wait(lambda: self.drawn("Restyle…"), "the way to Restyle")
        # Such a panel takes no press in its first half second.
        time.sleep(0.7)
        self.click("Restyle…")
        self.wait(lambda: self.drawn("Start over"), "Restyle")
        self.assertFalse(self.browser.snapshot().get("prompt"), "what the address said is gone")
        time.sleep(0.4)
        self.click("Dark page")
        self.wait(lambda: self.browser.eval("getComputedStyle(document.body).color") != "rgb(0, 0, 0)", "the page to go dark")
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Start over"), "Escape to close it")


del PageControlsCase, WindowKeysCase

if __name__ == "__main__":
    unittest.main()
