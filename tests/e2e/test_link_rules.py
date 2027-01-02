"""Where links from other apps open: the first rule that fits decides, with a
note that says so, and everything else opens as before.
"""

from __future__ import annotations

import json
import subprocess
import unittest

from test_shortcuts import WindowKeysCase

SPACES = [{"id": "home", "name": "Home", "icon": "house", "theme": None},
          {"id": "work", "name": "Work", "icon": "briefcase", "theme": None}]
RULES = [{"from": {"site": "tracker.localhost/issues"}, "to": "space:work"},
         {"from": {"site": "tracker.localhost"}, "to": "compact"}]


class LinkRulesTest(WindowKeysCase):
    shell_preferences = {"spaces": json.dumps(SPACES), "linkRules": json.dumps(RULES)}

    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/page")
        if self.drawn("Space Work"):  # where the test before this one ended
            self.browser.command("space go Home")
            self.wait(lambda: self.drawn("Space Home"), "Home to show")

    def send(self, url: str) -> None:
        """Another app opens a link in Merlin."""
        subprocess.run(["open", "-g", "-a", str(self.browser.app), url], check=True)

    def tab(self, url: str) -> dict | None:
        return next((tab for tab in self.browser.snapshot()["tabs"] if tab["url"] == url), None)

    def test_a_rule_puts_the_link_in_its_space(self) -> None:
        url = self.server.url("/issues/12", "tracker.localhost")
        self.send(url)
        tab = self.wait(lambda: self.tab(url), "the link to open")
        self.wait(lambda: self.tab(url).get("space") == "work", "it to open in Work")
        self.assertFalse(tab.get("pinned"))
        self.wait(lambda: self.drawn("Edit Rule"), "the note that says why")

    def test_anything_else_opens_as_before(self) -> None:
        url = self.server.url("/doc", "elsewhere.localhost")
        self.send(url)
        self.wait(lambda: self.tab(url), "the link to open")
        self.assertNotEqual(self.tab(url).get("space"), "work")

    def test_a_path_must_fit_whole(self) -> None:
        url = self.server.url("/issues-old", "tracker.localhost")
        before = len(self.browser.tabs())
        self.send(url)
        self.wait(lambda: any(page["url"] == url for page in self.browser.cdp.pages()), "the compact window")
        self.assertEqual(len(self.browser.snapshot()["tabs"]), before, "it belongs to no space")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
