"""First launch, interrupted setup, website-free practice, and Help replay."""
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import Merlin, PageServer, wait_until


class WelcomeTests(unittest.TestCase):
    def launch(self, **kwargs):
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, first_run=True, **kwargs)
        self.addCleanup(browser.close)
        return browser

    def advance(self, browser, step, progress=None):
        args = {"next": step}
        if progress is not None:
            args["progress"] = progress
        reply = browser.shell_call("welcome.advance", args)
        self.assertTrue(reply["ok"], reply)

    def stage(self, browser, expected, timeout=16):
        wait_until(lambda: browser.snapshot()["welcome"] == expected, timeout=timeout, message=f"setup stage {expected!r}")

    def lesson(self, browser):
        wait_until(lambda: browser.active_tab()["url"].split("#")[0].endswith("/MerlinTutorial.html"),
                   message="the bundled field guide")
        wait_until(lambda: browser.eval("document.title") == "The fjord crossing · Merlin field guide",
                   message="the fjord crossing to load")

    def follow_hint(self, browser):
        browser.press("f")
        hints = wait_until(lambda: browser.snapshot()["modal"].get("hints"), message="real link hints")
        self.assertEqual(len(hints), 1)
        browser.press(hints[0]["label"].lower())

    def test_drag_holds_the_live_film_until_release(self):
        with tempfile.TemporaryDirectory() as folder:
            gesture = Path(folder) / "gesture"
            browser = self.launch(extra_env={"MERLIN_E2E_OPENING_DRAG": str(gesture)})
            wait_until(lambda: browser.shell_call("test.shell", {"action": "state"})["result"]["ready"] > 0,
                       message="the welcome view to mount")
            gesture.write_text("press")
            wait_until(lambda: not gesture.exists(), message="a press in the center of the first-run window")
            # Hold beyond the whole 10.5-second cut, then let it finish.
            time.sleep(12)
            self.assertEqual(browser.snapshot()["welcome"], "intro")
            gesture.write_text("release")
            wait_until(lambda: not gesture.exists(), message="the release in the first-run window")
            self.stage(browser, "setup", timeout=23)

    def test_scroll_from_the_sculpture_through_setup(self):
        with tempfile.TemporaryDirectory() as folder:
            control = Path(folder) / "journey"
            result = Path(str(control) + ".result")
            browser = self.launch(extra_env={"MERLIN_E2E_SETUP_SCROLL": str(control)})

            def command(action):
                control.write_text(action)
                wait_until(lambda: not control.exists(), message=action)
                return result.read_text()

            def position():
                return float(command("position"))

            self.stage(browser, "setup", timeout=23)
            self.assertAlmostEqual(position(), 0, places=2)
            command("wheel -180")
            wait_until(lambda: 0.05 < position() < 0.60, message="wheel input over the settled falcon")
            self.assertAlmostEqual(float(command("camera")), position(), delta=0.025)
            command("wheel 180")
            wait_until(lambda: position() < 0.02, message="reverse scroll to the falcon")
            self.assertLess(float(command("camera")), 0.025)
            command("escape")
            wait_until(lambda: position() >= 0.99, message="keyboard descent to browser presets")
            command("press Start from scratch")
            command("press Continue")
            wait_until(lambda: browser.snapshot()["welcomeProgress"]["screen"] == "layout",
                       message="the selected source to open navigation")
            wait_until(lambda: position() >= 1.98, message="navigation in the same scroll document")
            # The import screen keeps its camera station even when this route skips it.
            self.assertAlmostEqual(float(command("camera")), 3.0, delta=0.035)
            command("press Back")
            wait_until(lambda: browser.snapshot()["welcomeProgress"]["screen"] == "source",
                       message="back to the source question")
            wait_until(lambda: 0.99 <= position() < 1.04, message="reverse navigation scroll")
            self.assertAlmostEqual(float(command("camera")), 1.0, delta=0.035)
            self.assertEqual(browser.snapshot()["welcomeProgress"]["source"], "fresh")

            def landed(screen, station):
                wait_until(lambda: browser.snapshot()["welcomeProgress"]["screen"] == screen,
                           message=f"committed setup question {screen}")
                wait_until(lambda: abs(float(command("camera")) - station) < 0.025,
                           message=f"camera arrival at {screen}")

            command("press Continue")
            landed("layout", 3)
            command("press In the sidebar, A vertical list of tabs")
            command("press Continue")
            landed("address", 4)
            command("press Skip")
            landed("newTab", 6)
            command("press Skip")
            landed("color", 12)

    def test_start_browsing_with_defaults_at_first_question(self):
        with tempfile.TemporaryDirectory() as folder:
            control = Path(folder) / "journey"
            browser = self.launch(extra_env={"MERLIN_E2E_SETUP_SCROLL": str(control)})
            self.stage(browser, "setup", timeout=23)
            control.write_text("escape")
            wait_until(lambda: not control.exists(), message="enter the first question")
            control.write_text("press Start browsing with defaults")
            wait_until(lambda: not control.exists(), message="leave setup with defaults")
            self.stage(browser, "")
            browser.restart()
            self.stage(browser, "")

    def test_keyboard_path_finishes_explicitly_and_keeps_choices(self):
        browser = self.launch()
        # Finishing the film also makes setup the restart point.
        self.stage(browser, "setup", timeout=23)
        appearance = dict(browser.snapshot()["appearance"], mode="dark", accent="ocean")
        self.assertTrue(browser.shell_call("appearance.set", appearance)["ok"])
        progress = {"screen": "workspace", "source": "fresh", "custom": True, "favorites": []}
        for screen in ("layout", "source", "layout", "position"):
            progress["screen"] = screen
            self.advance(browser, "setup", progress)
        browser.restart()
        self.stage(browser, "setup")
        self.assertEqual(browser.snapshot()["welcomeProgress"], progress)
        self.assertTrue(browser.shell_call("settings.set", {"key": "tabs", "value": "top"})["ok"])
        browser.write_config('[options]\nhint_chars = "sdfjkl"\n')
        before = len(browser.tabs())
        self.advance(browser, "tutorial")
        self.lesson(browser)
        for filename in ("MerlinAlpenglow.jpg", "MerlinAurora.jpg"):
            with self.subTest(artwork=filename):
                self.assertTrue(browser.eval(f"""new Promise(resolve => {{
                  const image = new Image();
                  image.onload = () => resolve(image.naturalWidth > 1000);
                  image.onerror = () => resolve(false);
                  image.src = {filename!r};
                }})"""))
        self.follow_hint(browser)
        wait_until(lambda: browser.active_tab()["url"].endswith("#lookout"), message="the second exercise")
        self.stage(browser, "practice")
        browser.press("G")
        wait_until(lambda: browser.eval("""
            scrollY > 0 && Math.abs(document.scrollingElement.scrollHeight - innerHeight - scrollY) <= 1
        """), message="the real end-of-page shortcut to finish scrolling to the lookout")
        self.follow_hint(browser)
        self.stage(browser, "ready")
        self.assertEqual(len(browser.tabs()), before + 1)
        self.advance(browser, "browse")
        self.stage(browser, "")
        wait_until(lambda: len(browser.tabs()) == before, message="the practice tab to close")
        browser.restart()
        self.stage(browser, "")
        self.assertEqual(browser.snapshot()["appearance"], appearance)
        self.assertEqual(browser.snapshot()["modal"]["tabLayout"], "top")

    def test_existing_user_can_replay_with_a_mouse(self):
        browser = self.launch(existing_profile=True)
        self.stage(browser, "")
        for _ in range(2):
            self.advance(browser, "tutorial")
            self.lesson(browser)
            browser.click_link('a[href="#lookout"]')
            wait_until(lambda: browser.eval("location.hash") == "#lookout", message="the second exercise")
            browser.click_link('a[href="#summit"]')
            wait_until(lambda: browser.eval("location.hash") == "#summit", message="the lookout")
            browser.click_link('a[href="#complete"]')
            self.stage(browser, "ready")
            self.advance(browser, "browse")
            self.stage(browser, "")
        browser.restart()
        self.stage(browser, "")

    def test_resumes_practice_and_finishing_screen(self):
        browser = self.launch()
        self.advance(browser, "tutorial")
        self.lesson(browser)
        browser.restart()
        self.stage(browser, "practice")
        self.lesson(browser)
        count = len(browser.tabs())
        self.advance(browser, "tutorial")
        self.assertEqual(len(browser.tabs()), count)
        self.advance(browser, "ready")
        browser.restart()
        self.stage(browser, "ready")
        health = browser.shell_call("test.shell", {"action": "state"})["result"]
        wait_until(lambda: browser.shell_call("test.shell", {"action": "state"})["result"]["ready"] > 0,
                   message="the finish screen to render")
        self.assertEqual(health["failures"], 0, health["lastError"])
        self.advance(browser, "import")
        wait_until(lambda: browser.active_tab()["url"] == "chrome://settings/importData", message="the importer")
        self.stage(browser, "")

    def test_native_host_renders_resumed_setup_screens(self):
        browser = self.launch()
        screens = ("source", "layout", "address", "command", "newTab", "position", "tidy",
                   "startup", "sharing", "habits", "color", "appearance", "material", "frame",
                   "siteColor", "details", "search", "privacy", "favorites", "system", "links",
                   "cli", "finish")
        for screen in screens:
            with self.subTest(screen=screen):
                self.advance(browser, "setup", {"screen": screen, "source": "fresh", "custom": True,
                                                 "favorites": ["github", "gmail"]})
                browser.restart()
                self.stage(browser, "setup")
                self.assertEqual(browser.snapshot()["welcomeProgress"]["screen"], screen)

                def rendered():
                    health = browser.shell_call("test.shell", {"action": "state"})["result"]
                    self.assertEqual(health["failures"], 0, health["lastError"])
                    return health["ready"] > 0

                wait_until(rendered, message="native setup to draw " + screen)

    def test_start_browsing_restores_catalog_pins_with_start_fresh(self):
        browser = self.launch()
        self.stage(browser, "setup", timeout=23)
        self.assertTrue(browser.shell_call("settings.set", {"key": "startup", "value": "start"})["ok"])
        progress = {"screen": "finish", "source": "chrome", "custom": False, "favorites": ["github", "github"]}
        self.advance(browser, "setup", progress)
        self.advance(browser, "browse")
        self.stage(browser, "")
        def github_pins():
            return [tab for tab in browser.tabs() if tab.get("pinned") and tab["url"].startswith("https://github.com/")]
        wait_until(github_pins, message="catalog pin")
        self.assertEqual(len(github_pins()), 1)
        favorite = next(t for t in browser.snapshot()["tabs"] if t["url"] == "https://github.com/")
        self.assertTrue(favorite["pinned"])
        self.assertTrue(favorite.get("deferredLoad"))
        self.assertEqual(favorite["title"], "GitHub")
        self.assertFalse(favorite["loading"])
        browser.restart()
        self.stage(browser, "")
        wait_until(github_pins, message="catalog pin restored")
        self.assertEqual(len(github_pins()), 1)
        pin_id = str(github_pins()[0]["id"])
        self.assertTrue(browser.shell_call("tabs.pin", {"tabId": pin_id, "pinned": False})["ok"])
        browser.restart()
        self.stage(browser, "")
        self.assertFalse(github_pins(), "removing a favorite must survive the next launch too")
