"""An address that is already open: Return goes to its tab, and Command-Return
opens it once more. In a design whose rows have a button for each; Echo's are
the address panel's (test_new_tab_dropdown)."""

from __future__ import annotations

import time
import unittest

from test_shortcuts import WindowKeysCase


class OpenAgainTest(WindowKeysCase):
    shell_preferences = {"newTabDesign": "keycap"}
    # What the highlighted row's button says, which does what Command-Return does.
    button = "Open again in a new tab"

    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/icon-page?name=Alpha")
        self.browser.browserctl("open", url=self.server.url("/icon-page?name=Beta"), where="tab")
        self.active("Beta")

    def titles(self) -> list[str]:
        return [tab["title"] for tab in self.browser.tabs()]

    def choose_alpha(self) -> None:
        """Moves to Alpha's open tab among the suggestions, wherever it is."""
        self.new_tab()
        # The first letters after a launch only start the history index: like
        # anyone typing, let it load before the last one.
        self.pointer("type Alph")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        time.sleep(0.5)
        self.pointer("type a")
        for _ in range(6):
            time.sleep(0.2)
            if self.drawn(self.button):
                return
            self.pointer("key down")
        self.fail("the open tab wasn't offered, with both ways to go")

    def test_return_goes_to_the_open_tab(self) -> None:
        self.choose_alpha()
        self.pointer("key return")
        self.active("Alpha")
        self.assertEqual(self.titles().count("Alpha"), 1)

    def test_command_return_opens_it_once_more(self) -> None:
        self.choose_alpha()
        self.pointer("key cmd-return")
        self.wait(lambda: self.titles().count("Alpha") == 2, "a second copy")
        self.active("Alpha")
        self.assertIn("Beta", self.titles())

    def test_the_button_does_the_same(self) -> None:
        self.choose_alpha()
        self.click(self.button)
        self.wait(lambda: self.titles().count("Alpha") == 2, "a second copy")


class ReturnOpensTest(OpenAgainTest):
    """With "When a page is already open" set to open it again: the two swap."""

    shell_preferences = {**OpenAgainTest.shell_preferences, "openPageReturn": "open"}
    button = "Switch to its tab"

    def test_return_goes_to_the_open_tab(self) -> None:
        self.choose_alpha()
        self.pointer("key cmd-return")
        self.active("Alpha")
        self.assertEqual(self.titles().count("Alpha"), 1)

    def test_command_return_opens_it_once_more(self) -> None:
        self.choose_alpha()
        self.pointer("key return")
        self.wait(lambda: self.titles().count("Alpha") == 2, "a second copy")
        self.active("Alpha")

    def test_the_button_does_the_same(self) -> None:
        self.choose_alpha()
        self.click(self.button)
        self.active("Alpha")
        self.assertEqual(self.titles().count("Alpha"), 1)


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
