"""What the shell shows over a page and keeps for a Space: a link's address, the page's size, a Space's colour."""

from __future__ import annotations

import json
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import E2E_BUNDLE_ID, Merlin, PageServer
from test_details import DetailsCase

HOME = {"id": "home", "name": "Home", "icon": "house", "theme": None}
WORK = {"id": "work", "name": "Work", "icon": "star", "theme": None}


def said(server: PageServer, host: str) -> str:
    """How `/all-link`'s address is said: left to right, whatever it is made of."""
    return f"\u200e{host}:{server.port}/one?from=here"


class LinkAddressTest(DetailsCase):
    def test_the_address_of_the_link_under_the_pointer_shows_and_goes(self) -> None:
        self.browser.open("/all-link")
        address = said(self.server, "localhost")
        self.assertFalse(self.drawn(address))
        session = self.page_session(self.browser.active_tab()["url"])
        self.browser.cdp.call("Input.dispatchMouseEvent", {"type": "mouseMoved", "x": 200, "y": 200}, session)
        self.wait(lambda: self.drawn(address), "the link's address")
        # Another page, with no link where the pointer is.
        self.browser.open("/no-link")
        self.wait(lambda: not self.drawn(address), "the address to go with its page")


class WebKitLinkAddressTest(DetailsCase):
    @classmethod
    def setUpClass(cls) -> None:
        directory = tempfile.TemporaryDirectory(prefix="merlin-e2e-touches-")
        cls.addClassCleanup(directory.cleanup)
        cls.pointer_file = Path(directory.name) / "keys"
        cls.server = PageServer()
        engines = {f"http://wk.localhost:{cls.server.port}": "webkit"}
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 shell_preferences={"siteEngines": json.dumps(engines)})
        except BaseException:
            cls.server.close()
            raise

    def test_a_webkit_tab_shows_its_links_too(self) -> None:
        self.browser.browserctl("open", url=self.server.url("/all-link", "wk.localhost"), where="tab")
        self.wait(lambda: self.server.webkit_requests("/all-link", "wk.localhost"), "WebKit to load the page")
        address = said(self.server, "wk.localhost")
        link = self.server.url("/one?from=here", "wk.localhost")
        self.wait(lambda: self.pointer(f"pagelink 700 400 {link}") == "ok", "WebKit's page to show")
        self.wait(lambda: self.drawn(address), "the link's address")
        self.pointer("pagelink 700 400")
        self.wait(lambda: not self.drawn(address), "the address to go with the pointer")


class PageSizeTest(DetailsCase):
    def says(self, size: str) -> bool:
        return size in self.pointer("texts").splitlines()

    def test_a_zoomed_page_says_its_size_and_goes_back(self) -> None:
        self.browser.open("/page")
        time.sleep(1)  # a size told as a page arrives is its site's own, and isn't shown
        self.assertFalse(self.drawn("Page size"))
        self.browser.command("browser zoom-in")
        self.wait(lambda: self.drawn("Page size") and self.says("110%"), "the page's new size")
        self.click("Zoom in")
        self.wait(lambda: self.says("125%"), "the next size up")
        self.click("Reset")
        self.wait(lambda: self.says("100%"), "the usual size")
        self.pointer("move -1 -1")
        self.wait(lambda: not self.drawn("Page size"), "the size to leave by itself")


class SpaceColourTest(DetailsCase):
    shell_preferences = {"spaces": json.dumps([HOME, WORK])}

    def colours(self) -> dict:
        read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.spaces"], capture_output=True, text=True)
        return {space["id"]: space.get("theme") for space in json.loads(read.stdout)} if read.returncode == 0 else {}

    def test_settings_colours_the_space_on_screen_and_no_other(self) -> None:
        self.browser.open("/page")
        self.pointer("key cmd-,")
        self.click("Search Settings")
        self.pointer("type space colour")
        self.click("Space colour, in Appearance")
        time.sleep(0.6)  # the row scrolls into view
        for name, colour in (("Red", "#C1575C"), ("Blue", "#4691C3")):
            self.click(name)
            self.wait(lambda: colour.lower() in json.dumps(self.colours().get("home")).lower(), f"{name} to be Home's")
            self.wait(lambda: self.pointer("selected Space colour") == name, f"{name} to be marked as chosen")
            self.assertIsNone(self.colours()["work"])


if __name__ == "__main__":
    unittest.main()
