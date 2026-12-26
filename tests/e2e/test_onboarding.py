"""First launch, interrupted setup and upgrades through the bundled WebKit UI."""

import subprocess
import tempfile
import time
import unittest
from pathlib import Path

from merlin_e2e import E2E_BUNDLE_ID, Merlin, PageServer, wait_until


class OnboardingTest(unittest.TestCase):
    def launch(self, preferences=None):
        server = PageServer()
        self.addCleanup(server.close)
        directory = tempfile.TemporaryDirectory(prefix="merlin-e2e-setup-")
        self.addCleanup(directory.cleanup)
        self.pointer = Path(directory.name) / "pointer"
        # A real pinned tab should be created without contacting GitHub.
        self.browser = Merlin(server, first_run=preferences is None, preferences=preferences,
                              extra_args=["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost"],
                              extra_env={"MERLIN_E2E_POINTER": str(self.pointer)})
        self.addCleanup(self.browser.close)

    def drive(self, command):
        result = self.pointer.with_suffix(".result")
        result.unlink(missing_ok=True)
        self.pointer.write_text(f"onboarding {command}")
        wait_until(result.exists, message=f"WebKit to answer {command!r}")
        return result.read_text()

    def wait_state(self, expected):
        def reached():
            self.assertEqual(self.drive("state"), expected)
            return True

        wait_until(reached, message=f"onboarding to reach {expected!r}")

    def assert_setup_open(self):
        self.assertTrue(self.browser.snapshot()["onboarding"])
        self.wait_state("film")

    def assert_choices(self):
        snapshot = self.browser.snapshot()
        self.assertFalse(snapshot["onboarding"])
        self.assertEqual(snapshot["appearance"]["mode"], "dark")
        self.assertEqual(snapshot["appearance"]["accent"], "iris")  # Orange
        self.assertFalse(snapshot["modal"]["modalBrowsing"])
        prefs = self.browser.shell_call("settings.get")["result"]
        self.assertEqual(prefs["tabs"], "side")
        self.assertEqual(prefs["startup"], "last")
        if self.engine:
            selected = [e["name"] for e in prefs["engines"] if e["id"] == prefs["engine"]]
            self.assertEqual(selected, [self.engine])
        self.assertFalse(prefs["adblock"]["enabled"])
        self.assertFalse(prefs["adblock"]["automatic"])
        pinned = [t["url"] for t in self.browser.tabs() if t["pinned"]]
        self.assertEqual(pinned, ["https://github.com/"])
        design = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.newTabDesign"],
                                capture_output=True, text=True)
        self.assertEqual(design.stdout.strip(), "keycap")
        spaces = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.spaces"], capture_output=True, text=True)
        self.assertIn("#d87249", spaces.stdout.lower())  # the Space wears Orange
        return True

    def test_interrupted_setup_returns_and_reviewed_choices_persist(self):
        self.launch()
        self.assert_setup_open()
        self.assertEqual(self.drive("next"), "ok")
        self.assertEqual(self.drive("dark"), "ok")
        self.browser.restart()
        self.assert_setup_open()
        original = self.browser.snapshot()
        self.assertEqual(original["appearance"]["mode"], "system")
        for action in ("next", "sidebar", "dark", "orange", "keycap", "next", "github", "next"):
            self.assertEqual(self.drive(action), "ok", action)
        prefs = self.browser.shell_call("settings.get")["result"]
        self.engine = None
        if not prefs["engineManaged"] and len(prefs["engines"]) > 1:
            self.engine = wait_until(lambda: self.drive("engine"), message="a second search engine")
            self.assertIn(self.engine, [e["name"] for e in prefs["engines"] if e["id"] != prefs["engine"]])
        for action in ("block", "next", "modal", "restore", "next"):
            self.assertEqual(self.drive(action), "ok", action)
        self.assertEqual(self.drive("state"), "review")
        self.assertEqual(self.browser.snapshot()["appearance"], original["appearance"])
        self.assertFalse(any(t["pinned"] for t in self.browser.tabs()))
        self.assertEqual(self.drive("finish"), "ok")
        self.wait_state("absent")
        wait_until(self.assert_choices, message="the reviewed settings to apply")
        snapshot = self.browser.snapshot()
        self.assertEqual(snapshot["activeTabId"], original["activeTabId"])
        favorite = next(t for t in snapshot["tabs"] if t["url"] == "https://github.com/")
        self.assertTrue(favorite["pinned"])
        self.assertTrue(favorite.get("deferredLoad"))
        self.assertFalse(favorite["loading"])
        self.browser.restart()
        wait_until(self.assert_choices, message="the saved settings and pin to return")
        self.assertEqual(self.drive("state"), "absent")

    def test_import_only_accepts_safe_entries_once_and_use_defaults_finishes(self):
        self.launch()
        self.assert_setup_open()
        original = self.browser.snapshot()["appearance"]
        # Send only fixtures to the native batch endpoint. Never enumerate
        # the user's other browsers or ask macOS for access to their data.
        for category in ("bookmarks", "history", "tabs"):
            marker = f"voyager-{category}"
            url = f"https://example.test/{marker}"
            entries = [{"url": url, "title": marker, "time": time.time() - 60},
                       {"url": "file:///example"}, {"url": "https://user@example.test/"}]
            batch = {"category": category, "entries": entries}
            for added in (1, 0):
                reply = self.browser.shell_call("setup.importBatch", batch)
                self.assertTrue(reply.get("ok"), reply)
                self.assertEqual(reply["result"], added)
            if category == "tabs":
                self.assertEqual([t["url"] for t in self.browser.tabs()].count(url), 1)
            else:
                def found():
                    reply = self.browser.shell_call(f"{category}.search", {"text": marker})
                    return [i["url"] for i in reply["result"]["items"]] == [url]

                wait_until(found, message=f"the imported {category} entry")
        self.assertEqual(self.drive("defaults"), "ok")
        self.wait_state("absent")
        self.browser.restart()
        snapshot = self.browser.snapshot()
        self.assertFalse(snapshot["onboarding"])
        self.assertEqual(snapshot["appearance"], original)

    def test_import_defers_tab_loads_and_preserves_pin_upgrades(self):
        self.launch()
        self.assert_setup_open()
        browser = self.browser
        server = browser.server
        active = browser.snapshot()["activeTabId"]
        rows = [{"url": server.url(f"/page?deferred={i}"), "title": f"Saved {i}"} for i in range(19)]
        args = {"category": "tabs", "entries": rows + [dict(rows[4], pinned=True)]}
        for added in (20, 0):
            reply = browser.shell_call("setup.importBatch", args)
            self.assertTrue(reply.get("ok"), reply)
            self.assertEqual(reply["result"], added)
        reply = browser.shell_call("setup.finish")
        self.assertTrue(reply.get("ok"), reply)
        self.wait_state("absent")
        snapshot = browser.snapshot()
        self.assertEqual(snapshot["activeTabId"], active)
        imported = [t for t in snapshot["tabs"] if "/page?deferred=" in t["url"]]
        self.assertCountEqual([t["url"] for t in imported], [row["url"] for row in rows])
        self.assertTrue(all(t.get("deferredLoad") and not t["loading"] for t in imported))
        self.assertFalse(any(t["discarded"] for t in imported), "unopened tabs should not show as asleep")
        pinned = [t for t in imported if t["pinned"]]
        self.assertEqual([t["title"] for t in pinned], ["Saved 4"])
        self.assertFalse(server.requests_to("/page?deferred="))
        reply = browser.shell_call("tabs.activate", {"tabId": pinned[0]["id"]})
        self.assertTrue(reply.get("ok"), reply)
        wait_until(lambda: server.requests_to("/page?deferred=4"), message="first activation loads the pin")
        self.assertEqual({r.path for r in server.requests_to("/page?deferred=")}, {"/page?deferred=4"})

    def test_existing_profile_without_a_setup_marker_is_not_a_new_install(self):
        look = {"mode": "light", "accent": "graphite", "reduceMotion": True}
        # Create a genuine Chromium profile, then relaunch as a user would,
        # without the test runner's first-run suppression. A hand-written
        # Preferences file alone still looks like a new user to Chromium.
        self.launch(preferences={"merlin": {"shell": {"appearance": look}}})
        self.browser._launch_command.remove("--no-first-run")
        self.browser.restart()
        snapshot = self.browser.snapshot()
        self.assertFalse(snapshot["onboarding"])
        self.assertEqual(snapshot["appearance"], look)
        self.assertEqual(self.drive("state"), "absent")
        self.assertFalse(self.browser.shell_call("setup.finish")["ok"])
        batch = {"category": "tabs", "entries": [{"url": "https://example.test/"}]}
        self.assertFalse(self.browser.shell_call("setup.importBatch", batch)["ok"])
        self.assertFalse(any(t["url"] == "https://example.test/" for t in self.browser.tabs()))
        # Another browser's spaces can come at any time, but never its history.
        spaces = {"category": "history", "spaces": True, "entries": [{"url": "https://example.test/", "time": time.time()}]}
        self.assertFalse(self.browser.shell_call("setup.importBatch", spaces)["ok"])
