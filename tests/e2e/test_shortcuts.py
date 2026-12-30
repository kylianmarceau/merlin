"""Shortcuts through Merlin's host window, without clicking or activating it.

DevTools sends keys straight to the page. That would miss both a stale
first responder after Return and keys lost when the tab switcher appears.
"""

from __future__ import annotations

import base64
import subprocess
import tempfile
import unittest
from pathlib import Path

from merlin_e2e import E2E_BUNDLE_ID, PAGE_HTML, Merlin, MerlinTestCase, PageServer


class WindowKeysCase(MerlinTestCase):
    preferences = {"browser": {"ctrl_tab_mru": False}}
    # More for Merlin's environment, as a test class wants it.
    extra_env: dict[str, str] = {}

    @classmethod
    def setUpClass(cls) -> None:
        directory = tempfile.TemporaryDirectory(prefix="merlin-e2e-shortcuts-")
        cls.addClassCleanup(directory.cleanup)
        cls.pointer_file = Path(directory.name) / "keys"
        cls.server = PageServer()
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file), **cls.extra_env},
                                 preferences=cls.preferences, shell_preferences=cls.shell_preferences)
        except BaseException:
            cls.server.close()
            raise

    def pointer(self, command: str) -> str:
        result = self.pointer_file.with_suffix(".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        self.wait(result.exists, f"the window to answer {command!r}")
        return result.read_text()

    def setUp(self) -> None:
        super().setUp()
        if self.pointer("unlabelled") == "unknown":
            self.skipTest("these shortcuts exercise the hosted GPUI window")
        self.addCleanup(self.shortcut, "ctrl-up")

    def shortcut(self, strokes: str) -> None:
        self.assertEqual(self.pointer(f"shortcut {strokes}"), "ok")

    def drawn(self, label: str) -> bool:
        return self.pointer(f"find {label}") != "none"

    def click(self, label: str) -> None:
        frame = self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, f"{label} to appear")
        x, y, w, h = map(float, frame.split())
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def open_tabs(self) -> None:
        self.browser.open("/icon-page?name=Alpha")
        for title in ("Beta", "Gamma", "Delta"):
            self.browser.browserctl("open", url=self.server.url(f"/icon-page?name={title}"), where="tab")
            self.active(title)
        self.assertEqual([tab["title"] for tab in self.browser.tabs()], ["Alpha", "Beta", "Gamma", "Delta"])

    def active(self, title: str) -> None:
        self.wait(lambda: self.browser.active_tab()["title"] == title, f"{title} to become active")

    def highlighted(self, title: str) -> None:
        self.wait(lambda: self.drawn("Cancel tab switch") and self.pointer(f"state {title}") == "1",
                  f"the switcher to highlight {title}")

    def new_tab(self) -> None:
        self.shortcut("cmd-t")
        self.wait(lambda: self.drawn("Search or enter an address"), "the new tab's search field")

    def submit(self, text: str) -> None:
        self.pointer(f"type {text}")
        self.wait(lambda: self.drawn("Suggestions"), "the suggestions")
        self.pointer("key return")


class ShortcutsTest(WindowKeysCase):
    def test_sidebar_and_page_keys_after_return(self) -> None:
        self.new_tab()
        # Hold the search response so Command-S must work during navigation.
        # Return a local result without relying on a particular search engine.
        session = self.browser.active_session()
        cdp = self.browser.cdp
        cdp.call("Fetch.enable", {"patterns": [{"resourceType": "Document"}]}, session)
        self.addCleanup(cdp.call, "Fetch.disable", {}, session)
        self.submit("merlin shortcut fixture")
        self.shortcut("cmd-s")

        def search_request():
            cdp.targets()  # Read pending events on the DevTools connection.
            return next((e["params"] for e in cdp.events if e.get("sessionId") == session
                         and e["method"] == "Fetch.requestPaused"), None)

        request = self.wait(search_request, "a search to start")
        self.assertIn("shortcut", request["request"]["url"])
        self.wait(lambda: self.browser.snapshot()["modal"]["sidebarHidden"], "Command-S to hide tabs")
        cdp.call("Fetch.fulfillRequest", {
            "requestId": request["requestId"], "responseCode": 200,
            "responseHeaders": [{"name": "Content-Type", "value": "text/html"}],
            "body": base64.b64encode(PAGE_HTML.encode()).decode(),
        }, session)
        self.wait(lambda: self.browser.eval("document.title === 'modal' && document.readyState === 'complete'", session),
                  "the search result to load")
        self.shortcut("cmd-s")
        self.wait(lambda: not self.browser.snapshot()["modal"]["sidebarHidden"], "Command-S to restore tabs")
        self.shortcut("z")
        self.wait(lambda: "z " in self.browser.page_log(),
                  f"an unbound key to reach the page (first responder {self.pointer('responder')})")
        self.shortcut("cmd-k")
        self.wait(lambda: self.drawn("Search commands"), "Command-K to open the command bar")
        self.pointer("key escape")

    def test_command_t_after_return_opens_exactly_one_more_tab(self) -> None:
        self.new_tab()
        url = self.server.url("/page?from=new-tab")
        self.submit(url)
        self.shortcut("cmd-t")
        self.wait(lambda: len(self.browser.tabs()) == 3 and self.drawn("Search or enter an address"),
                  "Command-T to open another search field")
        tabs = self.browser.tabs()
        self.assertEqual(len(tabs), 3)
        self.assertEqual(tabs[1]["url"], url)
        self.assertTrue(tabs[2]["active"])

    def test_control_tab_in_the_new_tab_field_previews_until_control_up(self) -> None:
        self.open_tabs()
        self.new_tab()
        original = self.browser.active_tab()["id"]
        for stroke, selected in (("ctrl-down tab", "Alpha"), ("tab", "Beta"), ("tab", "Gamma"),
                                 ("shift-tab", "Beta")):
            self.shortcut(stroke)
            self.highlighted(selected)
            self.assertEqual(self.browser.active_tab()["id"], original)
        self.shortcut("ctrl-up")
        self.active("Beta")
        self.wait(lambda: not self.drawn("Cancel tab switch"), "the switcher to close")

    def test_control_t_arrows_and_return_from_a_page(self) -> None:
        self.open_tabs()
        self.assertIs(self.browser.shell_call("modal.canStartControlT")["result"], True)
        self.shortcut("ctrl-down t")
        self.highlighted("Alpha")
        self.shortcut("right")
        self.highlighted("Beta")
        self.shortcut("left")
        self.highlighted("Alpha")
        self.shortcut("return")
        self.active("Alpha")
        self.shortcut("ctrl-up")
        self.assertFalse(self.drawn("Cancel tab switch"))

    def test_control_t_leaves_text_editing_alone(self) -> None:
        self.open_tabs()
        self.browser.open("/page")
        self.browser.focus("t")
        self.wait(lambda: self.browser.snapshot()["modal"]["mode"] == "Insert", "Insert mode")
        self.assertIs(self.browser.shell_call("modal.canStartControlT")["result"], False)
        self.shortcut("ctrl-down t ctrl-up")
        self.assertEqual(self.browser.active_tab()["title"], "modal")
        self.assertFalse(self.drawn("Cancel tab switch"))

    def test_two_gestures_before_a_repaint(self) -> None:
        self.open_tabs()
        self.shortcut("ctrl-down tab ctrl-up ctrl-down tab ctrl-up")
        self.active("Beta")

    def test_quick_taps_do_not_lose_steps_between_frames(self) -> None:
        self.open_tabs()
        self.shortcut("ctrl-down tab tab tab ctrl-up")
        self.active("Gamma")
        self.shortcut("ctrl-down shift-tab ctrl-up")
        self.active("Beta")
        self.assertFalse(self.drawn("Cancel tab switch"))


class RecentTabsTest(WindowKeysCase):
    preferences = {}  # Default to most recently used first.
    shell_preferences = {"newTabPopup": "on"}

    def test_popup_replaces_palette_and_yields_to_a_tab_change(self) -> None:
        self.open_tabs()
        self.shortcut("cmd-k")
        self.wait(lambda: self.drawn("Search commands"), "the command bar")
        self.new_tab()
        self.assertFalse(self.drawn("Search commands"))
        self.shortcut("ctrl-down tab escape ctrl-up")
        self.assertTrue(self.drawn("Search or enter an address"))
        self.shortcut("ctrl-down tab ctrl-up")
        self.active("Gamma")
        self.wait(lambda: not self.drawn("Search or enter an address"), "the popup to close")

    def test_submit_from_the_command_t_popup(self) -> None:
        self.new_tab()
        self.assertEqual(len(self.browser.tabs()), 1)
        url = self.server.url("/page?from=popup")
        self.pointer(f"type {url}")
        self.pointer("key return")
        self.shortcut("cmd-s")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the submitted address")
        self.assertEqual(len(self.browser.tabs()), 2)
        self.wait(lambda: self.browser.snapshot()["modal"]["sidebarHidden"], "Command-S to hide tabs")
        self.shortcut("cmd-s")
        self.wait(lambda: not self.browser.snapshot()["modal"]["sidebarHidden"], "Command-S to restore tabs")

    def test_recent_tabs_cancel_and_choose(self) -> None:
        self.open_tabs()
        self.shortcut("ctrl-down tab")
        self.wait(lambda: self.drawn("Recent tabs"), "the recent tabs switcher")
        self.highlighted("Gamma")
        self.shortcut("tab")
        self.highlighted("Beta")
        self.shortcut("escape")
        self.wait(lambda: not self.drawn("Recent tabs"), "Escape to cancel")
        self.shortcut("ctrl-up")
        self.active("Delta")
        self.shortcut("ctrl-down tab")
        self.wait(lambda: self.drawn("Recent tabs"), "the switcher to reopen")
        self.click("Alpha")
        self.active("Alpha")
        self.shortcut("ctrl-up")
        self.assertFalse(self.drawn("Recent tabs"))
        self.assertEqual(self.browser.active_tab()["title"], "Alpha")


class VerticalSwitcherTest(WindowKeysCase):
    preferences = {"browser": {"ctrl_tab_mru": True}}
    shell_preferences = {"ctrlTabLayout": "vertical"}

    def test_tabs_are_one_under_the_other(self) -> None:
        self.open_tabs()
        self.shortcut("ctrl-down tab")
        self.highlighted("Gamma")
        places = [tuple(map(float, self.pointer(f"find {title}").split()))
                  for title in ("Delta", "Gamma", "Beta", "Alpha")]
        self.assertEqual(len({x for x, *_ in places}), 1, "one column")
        self.assertEqual(places, sorted(places, key=lambda place: place[1]), "the most recent first")
        self.shortcut("tab tab")
        self.highlighted("Alpha")
        self.shortcut("ctrl-up")
        self.active("Alpha")


class TimingTest(WindowKeysCase):
    def choose_timing(self, title: str, expected: str) -> None:
        self.pointer("key cmd-,")
        self.click("General")
        # Accessibility reports offscreen controls too. Scroll the timing
        # segment into the middle of the pane before clicking it.
        x, y, w, h = map(float, self.pointer("find Search Settings").split())
        frame = self.wait(lambda: (f := self.pointer(f"find {title}")) != "none" and f, f"{title} to appear")
        top = float(frame.split()[1])
        dy = round(y + 250 - top)
        if dy < 0:
            self.pointer(f"scroll {x + w + 160} {y + h + 150} {dy}")
            self.wait(lambda: float(self.pointer(f"find {title}").split()[1]) < y + 400, "timing control in view")
        self.click(title)

        def saved() -> bool:
            read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.ctrlTabMode"],
                                  text=True, capture_output=True)
            return read.returncode == 0 and read.stdout.strip() == expected

        self.wait(saved, f"{title} to be saved")
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Search Settings"), "Settings to close")

    def test_switch_on_tab_release_or_immediately(self) -> None:
        self.open_tabs()
        self.choose_timing("On Tab release", "tabRelease")
        self.shortcut("ctrl-down tab-down")
        self.wait(lambda: self.drawn("Cancel tab switch"), "the preview while Tab is held")
        self.assertEqual(self.browser.active_tab()["title"], "Delta")
        self.shortcut("tab-up")
        self.active("Alpha")
        self.shortcut("tab")
        self.active("Beta")
        self.shortcut("ctrl-up")
        # A quick tap can release Control before Tab. Activate just once.
        self.shortcut("ctrl-down tab-down ctrl-up tab-up")
        self.active("Gamma")
        self.choose_timing("Immediately", "immediate")
        self.shortcut("ctrl-down tab-down")
        self.active("Delta")
        self.assertFalse(self.drawn("Cancel tab switch"))
        self.shortcut("tab-up tab")
        self.active("Alpha")
        self.shortcut("shift-tab ctrl-up")
        self.active("Delta")
        self.shortcut("ctrl-down tab tab tab ctrl-up")
        self.active("Gamma")
        self.assertFalse(self.drawn("Cancel tab switch"))
        self.browser.restart()
        self.browser.reset()
        self.open_tabs()
        self.shortcut("ctrl-down tab-down")
        self.active("Alpha")
        self.assertFalse(self.drawn("Cancel tab switch"))
        self.shortcut("tab-up ctrl-up")


if __name__ == "__main__":
    unittest.main()
