"""A pinned tab keeps its site: a link to another one opens beside it, and a
link within the site, or a sign-in, stays in the tab.
"""

from __future__ import annotations

import time
import unittest

from merlin_e2e import MerlinTestCase

HOME = "home.test"


class PinnedLinksTest(MerlinTestCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/page", HOME)
        self.browser.command("pin")
        self.wait(lambda: self.pinned() is not None, "the tab to be pinned")
        time.sleep(0.3)  # The interface keeps where it was pinned.

    def tabs(self) -> list[dict]:
        return self.browser.snapshot()["tabs"]

    def pinned(self) -> dict | None:
        return next((tab for tab in self.tabs() if tab.get("pinned")), None)

    def follow(self, url: str) -> None:
        self.browser.eval(f"""(() => {{
            const link = document.createElement('a');
            link.id = 'out'; link.href = {url!r}; link.textContent = 'A link out of here';
            link.style.cssText = 'position:fixed;left:0;top:0;z-index:9;background:white;padding:20px';
            document.body.append(link);
        }})()""")
        self.browser.click_link("#out")

    def test_a_link_to_another_site_opens_beside_it(self) -> None:
        before, url = len(self.tabs()), self.server.url("/doc", "elsewhere.test")
        self.follow(url)
        self.wait(lambda: any(tab["url"] == url for tab in self.tabs()), "the link to open")
        self.assertEqual(len(self.tabs()), before + 1)
        self.assertEqual(self.pinned()["url"], self.server.url("/page", HOME))

    def test_a_link_within_the_site_stays(self) -> None:
        before, url = len(self.tabs()), self.server.url("/doc", HOME)
        self.follow(url)
        self.wait(lambda: self.pinned()["url"] == url, "the pinned tab to follow it")
        self.assertEqual(len(self.tabs()), before)


class PinnedLinksOffTest(PinnedLinksTest):
    shell_preferences = {"pinnedTabsStay": "off"}

    def test_a_link_to_another_site_opens_beside_it(self) -> None:
        before, url = len(self.tabs()), self.server.url("/doc", "elsewhere.test")
        self.follow(url)
        self.wait(lambda: self.pinned()["url"] == url, "the pinned tab to follow it")
        self.assertEqual(len(self.tabs()), before)


del MerlinTestCase

if __name__ == "__main__":
    unittest.main()
