"""Command-S hides the tabs or shows them again, once for each press,
whatever the page is doing and wherever the keyboard and the pointer are.
"""

from __future__ import annotations

import time
import unittest

from test_shortcuts import WindowKeysCase

# A page with a use for Command-S of its own, as web editors have.
TAKES_IT = """(() => {
  window.saves = 0;
  addEventListener('keydown', (event) => {
    if (event.metaKey && event.key === 's') { saves += 1; event.preventDefault(); }
  }, true);
})()"""

# Longer than the tabs take to go, and any second change of mind.
SETTLED = 0.7


class HideKeyTest(WindowKeysCase):
    shell_preferences = {"sidebarFold": "hidden"}

    def setUp(self) -> None:
        super().setUp()
        self.browser.command("vertical-tabs on")
        self.browser.open("/page")
        self.pointer("move 700 400")
        if self.hidden():
            self.browser.command("sidebar")
        self.wait(lambda: not self.hidden(), "the tabs to show")
        time.sleep(SETTLED)
        # A click in the page gives it the keyboard, and it hears shortcuts
        # as it does in the window in front.
        self.assertEqual(self.pointer("front on"), "ok")
        self.addCleanup(self.pointer, "front off")
        self.pointer("pageclick 700 500")
        self.wait(lambda: "RenderWidgetHostView" in self.pointer("responder"), "the page to have the keyboard")

    def hidden(self) -> bool:
        return self.browser.snapshot()["modal"].get("sidebarHidden") is True

    def press_hides(self, stroke: str = "cmd-s", wanted: bool = True) -> None:
        self.shortcut(stroke)
        self.wait(lambda: self.hidden() is wanted, f"{stroke} to {'hide' if wanted else 'show'} the tabs", timeout=3)
        time.sleep(SETTLED)
        self.assertIs(self.hidden(), wanted, "it changed again")

    def test_each_press_counts_once(self) -> None:
        for wanted in (True, False, True, False):
            self.press_hides(wanted=wanted)

    def test_a_held_key_is_one_press(self) -> None:
        self.press_hides("hold-cmd-s")
        self.press_hides("hold-cmd-s", wanted=False)

    def test_a_page_that_takes_the_key(self) -> None:
        self.browser.eval(TAKES_IT)
        self.press_hides()
        self.press_hides(wanted=False)

    def test_passthrough_gives_the_page_its_key(self) -> None:
        self.browser.eval(TAKES_IT)
        self.browser.press("<C-v>")
        self.addCleanup(self.browser.press, "<S-Esc>")
        self.shortcut("cmd-s")
        self.wait(lambda: self.browser.eval("saves") == 1, "the page to hear it")
        time.sleep(SETTLED)
        self.assertFalse(self.hidden(), "the tabs hid as well")

    def test_a_busy_page(self) -> None:
        self.browser.keep_page_busy(4)
        started = time.monotonic()
        self.shortcut("cmd-s")
        self.wait(self.hidden, "the tabs to hide", timeout=8)
        self.assertLess(time.monotonic() - started, 1.5, "it waited for the page")

    def test_from_a_text_field(self) -> None:
        self.browser.focus("t")
        self.press_hides()
        self.press_hides(wanted=False)

    def test_quick_presses(self) -> None:
        self.shortcut("cmd-s cmd-s cmd-s")
        self.wait(self.hidden, "three presses to hide the tabs")
        time.sleep(SETTLED)
        self.assertTrue(self.hidden())

    def test_with_the_pointer_on_the_tabs(self) -> None:
        self.pointer("move 100 300")
        time.sleep(0.2)
        self.press_hides()
        self.wait(lambda: not self.drawn("New tab"), "the sidebar to leave from under the pointer", timeout=3)
        # Moving on it a little isn't asking for it back.
        self.pointer("move 104 306")
        time.sleep(SETTLED)
        self.assertFalse(self.drawn("New tab"))

    def test_the_tabs_across_the_top(self) -> None:
        self.browser.command("vertical-tabs off")
        self.pointer("move 700 20")
        time.sleep(SETTLED)
        self.press_hides()
        self.wait(lambda: not self.drawn("New tab"), "the strip to leave from under the pointer", timeout=3)
        self.press_hides(wanted=False)


if __name__ == "__main__":
    unittest.main()
