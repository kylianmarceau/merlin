"""Hiding parts of a page: gz letters its blocks, a letter or a click hides
one, and the site stays without it until it is put back.
"""

from __future__ import annotations

import time
import unittest

from test_shortcuts import WindowKeysCase


class HideOnPageTest(WindowKeysCase):
    asked_sites = 0

    def setUp(self) -> None:
        super().setUp()
        # What is hidden stays with the site, so each test has one of its own.
        HideOnPageTest.asked_sites += 1
        self.host = f"hide{self.asked_sites}.localhost"
        self.browser.open("/blocks", self.host)

    def shows(self, selector: str) -> bool:
        return self.browser.eval(f"getComputedStyle(document.querySelector({selector!r})).display") != "none"

    def mode(self) -> dict:
        return self.browser.snapshot()["modal"].get("hide") or {}

    def hidden_here(self) -> int:
        shown = self.browser.snapshot()
        return next(tab for tab in shown["tabs"] if tab["id"] == shown["activeTabId"]).get("hidden") or 0

    def start(self) -> None:
        self.press("gz")
        self.wait(lambda: self.mode().get("on"), "the letters")
        time.sleep(0.3)

    def test_a_letter_hides_and_the_site_remembers(self) -> None:
        self.start()
        self.press("s")  # A is what floats over the page, then its parts from the top.
        self.wait(lambda: not self.shows("header"), "the header to go")
        self.assertTrue(self.shows("article"))
        self.assertTrue(self.mode()["on"], "there may be more to hide")
        self.assertEqual(self.mode()["last"]["label"], "Header")
        self.assertEqual(self.hidden_here(), 1)
        self.press("<Esc>")
        self.wait(lambda: not self.mode().get("on"), "Escape to finish")
        self.browser.command("reload")
        time.sleep(0.5)
        self.wait(lambda: self.browser.eval("document.readyState") == "complete", "the page again")
        self.assertFalse(self.shows("header"), "it came back with a reload")
        self.browser.open("/blocks", "elsewhere.localhost")
        self.assertTrue(self.shows("header"), "another site lost its own")

    def test_a_block_is_known_by_more_than_a_builds_class(self) -> None:
        self.start()
        self.browser.command("hide done")
        self.wait(lambda: not self.mode().get("on"), "Done to finish")
        self.start()
        box = self.browser.eval("(() => { const r = document.querySelector('aside').getBoundingClientRect();"
                                " return [r.left + r.width / 2, r.bottom - 12]; })()")
        for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
            self.browser.cdp.call("Input.dispatchMouseEvent", {
                "type": kind, "x": box[0], "y": box[1], "clickCount": 0 if kind == "mouseMoved" else 1,
                "button": "none" if kind == "mouseMoved" else "left"}, self.browser.active_session())
        self.wait(lambda: not self.shows("aside"), "a click to hide the block under it")
        kept = self.browser.shell_call("settings.get")["result"]["adblock"]["hidden"]
        mine = [entry for entry in kept if entry["site"] == self.host]
        self.assertEqual([entry["label"] for entry in mine], ["Trending"])
        self.assertNotIn("css-", mine[0]["selector"], "that name goes with the site's next build")

    def test_undo_and_put_back(self) -> None:
        self.start()
        self.press("s")
        self.wait(lambda: not self.shows("header"), "the header to go")
        self.browser.command("hide undo")
        self.wait(lambda: self.shows("header"), "Undo to bring it back")
        self.press("s")
        self.wait(lambda: not self.shows("header"), "it to go again")
        self.press("<Esc>")
        self.wait(lambda: not self.mode().get("on"), "Escape to finish")
        self.assertTrue(self.browser.shell_call("site.info").get("ok"))
        listed = self.browser.prompt()["hidden"]
        self.assertEqual([entry["label"] for entry in listed], ["Header"])
        self.click("Put Back")
        self.wait(lambda: self.shows("header"), "Put Back to show it")
        self.wait(lambda: self.hidden_here() == 0, "the count to go")
        self.browser.answer_prompt("done")

    def test_it_stays_hidden_with_blocking_off(self) -> None:
        self.browser.command("adblock off")
        self.addCleanup(self.browser.command, "adblock on")
        self.browser.open("/blocks", self.host)
        self.start()
        self.press("s")
        self.wait(lambda: not self.shows("header"), "the header to go")
        self.press("<Esc>")
        self.browser.open("/blocks?again", self.host)
        self.assertFalse(self.shows("header"))


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
