"""The panel behind the button at the end of the toolbar's address field: what
the page can do, its extensions, and how its site is set up. Each test presses
what a person would and checks what came of it, in the page or the browser.
"""

from __future__ import annotations

import itertools
import json
import os
import time
import unittest

from test_auto_pip import video_with_sound
from test_shortcuts import WindowKeysCase

SPACES = [{"id": "home", "name": "Home", "icon": "house"}, {"id": "work", "name": "Work", "icon": "briefcase"}]
BUTTON = "Page controls"
# What is set for a site stays with it, so each test has one of its own.
HOSTS = (f"controls{number}.localhost" for number in itertools.count(1))


class PageControlsCase(WindowKeysCase):
    shell_preferences = {"spaces": json.dumps(SPACES)}

    def setUp(self) -> None:
        super().setUp()
        if self.browser.snapshot()["modal"].get("tabLayout") != "top":
            self.browser.command("vertical-tabs off")
            self.wait(lambda: self.browser.snapshot()["modal"].get("tabLayout") == "top", "the tabs on top")
        self.host = next(HOSTS)
        self.browser.open("/page", self.host)
        self.addCleanup(self.close)

    def frame(self, label: str) -> list[float]:
        """Where `label` is once it has stopped moving, as the panel unfolds."""
        places: list[str] = []

        def still() -> bool:
            places.append(self.pointer(f"find {label}"))
            return len(places) > 2 and places[-1] != "none" and len(set(places[-3:])) == 1

        self.wait(still, f"{label} to appear and settle")
        return [float(v) for v in places[-1].split()]

    def click(self, label: str) -> None:
        x, y, w, h = self.frame(label)
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def is_open(self) -> bool:
        return self.drawn("Get extensions")

    def open(self) -> None:
        if not self.is_open():
            self.click(BUTTON)
            self.wait(self.is_open, "the panel to open")

    def close(self) -> None:
        """Closes the panel, turned to Restyle or not."""
        there = lambda: self.is_open() or self.drawn("Start over")
        if there():
            self.pointer("key escape")
            self.wait(lambda: not there(), "the panel to close")

    def tab(self) -> dict:
        shown = self.browser.snapshot()
        return next(tab for tab in shown["tabs"] if tab["id"] == shown["activeTabId"])


class ToolbarTest(PageControlsCase):
    def test_the_address_runs_to_the_toolbars_end(self) -> None:
        field, button = self.frame("Address and search"), self.frame(BUTTON)
        width = self.browser.eval("innerWidth")
        # The button is inside the field's end, which is a few points from the page's.
        self.assertGreater(button[0] + button[2], width - 16)
        self.assertLess(field[0], 200)
        self.assertAlmostEqual(button[1] + button[3] / 2, field[1] + field[3] / 2, delta=1)
        self.assertFalse(self.drawn("Extensions"), "its extensions are in the panel")

    def test_a_page_others_could_read_says_so_until_the_field_opens(self) -> None:
        warned = lambda: "Connection is not secure" in self.pointer("texts").split("\n")
        self.assertFalse(warned(), "nothing sent to this Mac itself leaves it")
        local = self.frame("Address and search")
        self.browser.open("/page", "controls.test")
        self.wait(warned, "the warning")
        field = self.frame("Address and search")
        self.assertGreater(field[0], local[0] + 40, "it is before the address")
        self.click("Address and search")
        self.wait(lambda: not warned(), "the warning to make way")
        self.assertAlmostEqual(self.frame("Address and search")[0], local[0], delta=0.6)
        self.pointer("key escape")
        self.wait(warned, "the warning to come back")
        self.assertEqual(self.frame("Address and search"), field)
        self.open()
        self.click("Not secure")
        self.wait(lambda: any("not private" in words for words in self.pointer("texts").split("\n")), "what that means")

    def test_the_corner_has_the_space_and_downloads(self) -> None:
        space, downloads, button = self.frame("Space Home"), self.frame("Downloads"), self.frame(BUTTON)
        self.assertLess(space[0] + space[2], downloads[0] + 1)
        self.assertAlmostEqual(space[1], downloads[1], delta=1)
        self.assertEqual(space[2:], downloads[2:], "one is as large as the other: an icon, no name")
        self.assertLess(downloads[1] + downloads[3], button[1], "they are above the toolbar")

    def test_the_pages_buttons_come_with_the_pointer(self) -> None:
        self.pointer("move -1 -1")
        labels = ("Copy link", "Open split view")
        self.wait(lambda: not any(self.drawn(label) for label in labels), "the buttons to leave")
        x, y, _, h = self.frame(BUTTON)
        self.pointer(f"move {x - 300} {y + h / 2}")
        self.wait(lambda: all(self.drawn(label) for label in labels), "the buttons to come")
        at = [self.frame(label)[0] for label in labels]
        self.assertEqual(at, sorted(at))
        self.assertLess(at[-1], x)
        self.click("Copy link")
        self.assertEqual(self.wait(lambda: self.pointer("clipboard").startswith("http") and self.pointer("clipboard"),
                                   "the address on the clipboard"), self.browser.active_tab()["url"])
        self.pointer("move -1 -1")

    def test_one_press_opens_it_and_the_next_or_escape_closes_it(self) -> None:
        self.open()
        self.click(BUTTON)
        self.wait(lambda: not self.is_open(), "the button to close it")
        self.open()
        self.pointer("key escape")
        self.wait(lambda: not self.is_open(), "Escape to close it")

    def test_everything_in_it_has_a_name(self) -> None:
        self.open()
        self.click("More")
        self.frame("Print…")
        self.assertEqual(self.pointer("unlabelled"), "none")

    def test_a_new_tab_has_only_the_extensions(self) -> None:
        self.new_tab()
        self.open()
        for label in ("Share", "Find in page", "Zoom in", "More", "Keep awake, Off"):
            self.assertFalse(self.drawn(label), f"{label} has no page to act on")


class PageToolsTest(PageControlsCase):
    extra_args = ["--autoplay-policy=no-user-gesture-required"]

    def finding(self) -> bool:
        return (self.browser.snapshot().get("find") or {}).get("visible", False)

    def test_zoom(self) -> None:
        self.open()
        self.click("Zoom in")
        self.wait(lambda: self.drawn("110%"), "the size in the panel")
        self.wait(lambda: self.browser.eval("devicePixelRatio") > 2 or self.browser.eval("innerWidth") < 1250,
                  "the page to grow")
        self.assertTrue(self.is_open(), "the panel stays for another step")
        self.click("110%")
        self.wait(lambda: self.drawn("100%"), "the page's own size")

    def test_find_opens_the_find_bar(self) -> None:
        self.open()
        self.click("Find in page")
        self.wait(lambda: not self.is_open(), "the panel to make room")
        self.wait(self.finding, "the find bar")
        self.pointer("key escape")
        self.wait(lambda: not self.finding(), "the find bar to close")

    def test_mute_is_there_while_something_plays(self) -> None:
        self.open()
        self.assertFalse(self.drawn("Mute"), "nothing plays")
        self.close()
        self.browser.eval("""(async () => { const audio = window.audio = new AudioContext(); await audio.resume();
            const tone = audio.createOscillator(), gain = audio.createGain(); gain.gain.value = 0.02;
            tone.connect(gain).connect(audio.destination); tone.start(); return true; })()""")
        self.addCleanup(self.browser.eval, "window.audio && audio.close().then(() => true)")
        self.wait(lambda: self.tab().get("audible"), "the tab to play")
        self.open()
        self.click("Mute")
        self.wait(lambda: self.tab().get("muted"), "the tab to be muted")
        self.click("Unmute")
        self.wait(lambda: not self.tab().get("muted"), "its sound to come back")


class WebKitToolsTest(PageControlsCase):
    """The same tools on a page WebKit shows, which Chromium's own can't reach."""

    @classmethod
    def setUpClass(cls) -> None:
        super().setUpClass()
        movie, respond = video_with_sound(), cls.server.respond

        def serve(host: str, path: str):
            if path == "/clip.mp4":
                return 200, "video/mp4", movie, {"Accept-Ranges": "bytes"}
            if path.split("?")[0] == "/clip":
                # Silent, so that it may start by itself.
                return 200, "text/html", b"""<title>clip</title><video id=v src=/clip.mp4 muted autoplay loop playsinline></video><script>
                  const report = what => fetch('/report?' + what);
                  v.addEventListener('playing', () => {
                    if (location.search.includes('paused')) v.pause();
                    report('ready');
                  }, { once: true });
                  v.addEventListener('webkitpresentationmodechanged', () => report('mode=' + v.webkitPresentationMode));
                </script>""", {}
            return respond(host, path)

        cls.server.respond = serve

    def reported(self, what: str) -> bool:
        return any(r.path == "/report?" + what for r in self.server.webkit_requests("/report", self.host))

    def said(self, words: str) -> bool:
        return words in self.pointer("texts").split("\n")

    def in_webkit(self, path: str) -> None:
        self.browser.open(path, self.host)
        # Back in Chromium for the next test, by an address that isn't the
        # page waiting behind WebKit's: reopening that one shows nothing new.
        self.addCleanup(self.browser.open, "/page?after-webkit")
        self.open()
        self.click("Engine, Chromium")
        self.wait(lambda: self.server.webkit_requests(path, self.host), "WebKit to load the page")
        self.open()
        self.frame("Engine, WebKit")

    def test_find_counts_and_closes(self) -> None:
        self.in_webkit("/page")
        self.click("Find in page")
        self.wait(lambda: self.drawn("Close find"), "the find bar")
        self.pointer("type rich")
        self.wait(lambda: self.said("1 of 1"), "the word to be found")
        self.pointer("type er")
        self.wait(lambda: self.said("No matches"), "a word that isn't there")
        self.click("Close find")
        self.wait(lambda: not self.drawn("Close find"), "the find bar to close")

    def test_mute_and_float_are_there_for_a_video(self) -> None:
        self.in_webkit("/page")
        self.assertFalse(self.drawn("Mute") or self.drawn("Float video"), "nothing here plays")
        self.close()
        self.browser.browserctl("open", url=self.server.url("/clip", self.host), where="current")
        self.wait(lambda: self.server.webkit_requests("/clip", self.host), "WebKit to load the video")
        self.open()
        self.frame("Float video")
        self.click("Mute")
        self.click("Unmute")
        self.frame("Mute")

    @unittest.skipUnless(os.environ.get("MERLIN_E2E_PIP") == "1", "shows a floating window; set MERLIN_E2E_PIP=1")
    def test_a_video_floats_and_comes_back_though_it_is_silent_or_paused(self) -> None:
        self.in_webkit("/page")
        self.close()
        for path in ("/clip?silent", "/clip?paused"):
            with self.subTest(path):
                self.server.clear()
                self.browser.browserctl("open", url=self.server.url(path, self.host), where="current")
                self.wait(lambda: self.reported("ready"), "the video to start")
                for mode in ("picture-in-picture", "inline"):
                    self.open()
                    self.click("Float video")
                    self.wait(lambda: self.reported("mode=" + mode), f"the video to be {mode}")
                    self.close()


class SiteTest(PageControlsCase):
    def loads(self) -> int:
        return len(self.server.chromium_requests("/page", self.host))

    def test_ad_blocking_is_set_for_the_site_and_the_page_loads_again(self) -> None:
        self.open()
        for before, after in (("On", "Off here"), ("Off here", "On")):
            loads = self.loads()
            self.click(f"Ad blocking, {before}")
            self.frame(f"Ad blocking, {after}")
            self.wait(lambda: self.loads() > loads, "the page to load again")

    def test_the_engine_moves_there_and_back(self) -> None:
        self.open()
        self.click("Engine, Chromium")
        self.wait(lambda: self.server.webkit_requests("/page", self.host), "WebKit to load the page")
        self.open()
        self.frame("Engine, WebKit")
        self.assertFalse(self.drawn("Permissions, See them all"), "Chromium's permissions aren't WebKit's")
        self.click("Zoom in")
        self.wait(lambda: self.drawn("110%") or self.drawn("115%"), "WebKit's page to grow")
        loads = self.loads()
        self.click("Engine, WebKit")
        self.wait(lambda: self.loads() > loads, "Chromium to have the page back")
        self.open()
        self.frame("Engine, Chromium")

    def test_permissions_open_the_sites_own(self) -> None:
        self.open()
        self.click("Permissions, See them all")
        self.wait(lambda: "siteDetails" in self.browser.active_tab()["url"], "the site's settings")
        self.assertIn(self.host, self.browser.active_tab()["url"])

    def test_keep_awake(self) -> None:
        self.open()
        self.click("Keep awake, Off")
        self.wait(lambda: self.tab().get("keepAwake"), "the tab to be kept awake")
        self.click("Keep awake, On")
        self.wait(lambda: not self.tab().get("keepAwake"), "it to sleep again")

    def test_hide_parts_and_put_one_back(self) -> None:
        self.browser.open("/blocks", self.host)
        self.open()
        self.click("Restyle")
        self.click("Hide parts, Point at something to hide it")
        self.wait(lambda: (self.browser.snapshot()["modal"].get("hide") or {}).get("on"), "the letters")
        time.sleep(0.3)
        self.press("s")
        shows = lambda: self.browser.eval("getComputedStyle(document.querySelector('header')).display") != "none"
        self.wait(lambda: not shows(), "the header to go")
        self.press("<Esc>")
        self.wait(lambda: not (self.browser.snapshot()["modal"].get("hide") or {}).get("on"), "Escape to finish")
        self.open()
        self.click("Restyle")
        self.pointer("menu")
        self.pointer("pick Put Back Header")
        self.click("Hide parts, 1 hidden: Header")
        self.wait(shows, "the header to come back")

    def test_its_links_open_in_a_space(self) -> None:
        self.open()
        self.pointer("menu")
        self.pointer("pick Work")
        self.click("Opens in, Any Space")
        self.frame("Opens in, Work")
        self.pointer("pick Any Space")
        self.click("Opens in, Work")
        self.frame("Opens in, Any Space")

    def test_forgetting_is_held_down_then_signs_out(self) -> None:
        self.browser.eval("document.cookie = 'signed=in; max-age=600'")
        self.open()
        self.click("More")
        # It can't be undone, so a press only says what holding it does.
        said = lambda words: words in self.pointer("texts").split("\n")
        means = "Signs you out of it. History, bookmarks and downloads stay."
        self.assertFalse(said(means))
        self.click("Forget this site")
        self.wait(lambda: said(means), "what it does")
        self.assertIn("signed=in", self.browser.eval("document.cookie"), "a press isn't enough")
        self.wait(lambda: not said(means), "the line to fold away")
        x, y, w, h = self.frame("Forget this site")
        self.pointer(f"dragwait {x + w / 2} {y + h / 2} {x + w / 2} {y + h / 2} 1200")
        self.wait(lambda: self.browser.eval("document.cookie") == "", "the site's cookies to go")
        self.wait(lambda: self.drawn("Forgotten"), "the button to say so")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
