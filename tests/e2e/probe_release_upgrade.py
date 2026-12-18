"""Replace a disposable copy of one Merlin release with another and reopen its profile."""

from __future__ import annotations

import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

from merlin_e2e import E2E_BUNDLE_ID, ROOT, CdpError, macho_uuids
from test_space_data import PasswordManagerCase


class ReleaseUpgrade(PasswordManagerCase):
    def replace_test_app(self) -> None:
        current = self.browser.app
        source = Path(os.environ["MERLIN_UPGRADE_APP"]).expanduser().resolve(strict=True)
        # Only the runner's own disposable bundle can be replaced.
        self.assertEqual(current.parent.parent, Path(tempfile.gettempdir()).resolve())
        self.assertTrue(current.parent.name.startswith("merlin-e2e-app."))
        self.assertEqual(current.name, "Merlin.app")

        def info(app):
            return plistlib.loads((app / "Contents/Info.plist").read_bytes())

        before, after = info(current), info(source)
        self.assertEqual(before["CFBundleIdentifier"], E2E_BUNDLE_ID)
        self.assertEqual(after["CFBundleIdentifier"], "io.github.kylianmarceau.merlin")
        self.assertNotEqual(before["MerlinVersion"], after["MerlinVersion"])
        subprocess.run(["codesign", "--verify", "--deep", "--strict", source], check=True)
        with tempfile.TemporaryDirectory(dir=current.parent) as stage:
            replacement = Path(stage) / "Merlin.app"
            subprocess.run(["ditto", source, replacement], check=True)
            subprocess.run(["xattr", "-dr", "com.apple.quarantine", replacement], check=True)
            subprocess.run(["/usr/libexec/PlistBuddy", "-c", f"Set :CFBundleIdentifier {E2E_BUNDLE_ID}",
                            replacement / "Contents/Info.plist"], check=True)
            subprocess.run([sys.executable, ROOT / "scripts/sign_app.py", replacement],
                           check=True, stdout=subprocess.DEVNULL)
            self.assertEqual(macho_uuids(source / "Contents/MacOS/Merlin"),
                             macho_uuids(replacement / "Contents/MacOS/Merlin"))

            def replace_after_exit():
                backup = Path(stage) / "Previous.app"
                current.rename(backup)
                try:
                    replacement.rename(current)
                except OSError:
                    backup.rename(current)
                    raise

            # Exercise the real upgrade path with the first-run check enabled.
            self.browser._launch_command.remove("--no-first-run")
            self.browser.restart(replace_after_exit)
            self.assertFalse(self.browser.snapshot().get("onboarding", False))
        self.assertEqual(info(current)["MerlinVersion"], after["MerlinVersion"])
        print(f"Profile reopened after replacing {before['MerlinVersion']} with {after['MerlinVersion']}", flush=True)

    def test_existing_profile(self):
        browser = self.browser

        # A Space with its own data, renamed: its record lives in the shell's
        # user defaults (MerlinShell.spaces), which both shells read.
        def catalog():
            read = subprocess.run(["defaults", "read", E2E_BUNDLE_ID, "MerlinShell.spaces"],
                                  capture_output=True, text=True)
            return json.loads(read.stdout) if read.returncode == 0 else []

        data, work, _ = self.show_work()
        browser.command("space rename CarriedOver")
        self.wait(lambda: any(s["name"] == "CarriedOver" and s.get("data") == data for s in catalog()),
                  "the renamed Space's record")
        browser.command("space close")
        self.wait(lambda: any(s["name"] == "CarriedOver" and s.get("closed") for s in catalog()), "the closed Space")
        self.wait(lambda: self.on_screen() == ["Default"], "Home on screen before the replacement")

        self.save_credential(browser.active_session(), "upgrade-fixture")
        page = browser.open("/page?upgrade-saved-article")
        browser.eval("document.cookie = 'upgrade=kept; max-age=3600'")

        def saved_urls(method):
            reply = browser.shell_call(method, {"text": "upgrade-saved-article"})
            self.assertTrue(reply.get("ok"), reply)
            return [item.get("url") for item in reply["result"]["items"]]

        bookmark = browser.shell_call("tabs.bookmark", {"tabId": browser.snapshot()["activeTabId"], "bookmarked": True})
        self.assertTrue(bookmark.get("ok"), bookmark)
        self.wait(lambda: page in saved_urls("bookmarks.search"), "the bookmark on the previous release")
        config = "[options]\nscroll_step = 100\n"
        browser.write_config(config)
        workspaces = ["research", "reading"]
        for name in workspaces:
            browser.command(f"space save {name}")
            self.wait(lambda: (browser.workspace_dir / f"{name}.json").exists(), f"saved workspace {name}")
        self.wait(lambda: page in saved_urls("history.search"), "the visit on the previous release")

        self.replace_test_app()
        self.assertEqual(browser.active_tab()["url"], page)

        def restored():
            # The restored page may still be swapping documents, which throws.
            try:
                return browser.eval("location.href + ' ' + document.readyState") == f"{page} complete"
            except CdpError:
                return False

        self.wait(restored, "the restored page to load")
        # DevTools context IDs may change every time the browser launches.
        self.home_context = next(p["browserContextId"] for p in self.pages() if p["url"] == page)
        self.assertEqual(browser.eval("document.cookie"), "upgrade=kept")
        self.assertIn(page, saved_urls("bookmarks.search"))
        self.assertIn(page, saved_urls("history.search"))
        self.assertEqual(browser.config_file.read_text(), config)
        self.press("j")
        self.wait(lambda: browser.scroll_y() == 100, "the configured scroll distance on the new release")
        listed = browser.browserctl("workspace", action="list")
        self.assertTrue(listed.get("ok"), listed)
        for name in workspaces:
            self.assertIn(name, json.dumps(listed["result"]))
            saved = json.loads((browser.workspace_dir / f"{name}.json").read_text())
            self.assertIn(page, [tab["url"] for tab in saved["tabs"]])
        session = browser.active_session()
        self.load(session, self.manager_url)
        self.assertEqual(self.saved_users(session), ["upgrade-fixture"])
        self.assertTrue(any(s["name"] == "CarriedOver" and s.get("data") == data for s in catalog()))
        browser.command("space go CarriedOver")
        self.wait(lambda: self.on_screen() == [data], "the Space reopened with its own data")
        target = self.wait(lambda: next(iter(self.pages_with_other_data()), None), "the Space's page")
        work = browser.cdp.session_for(target["targetId"])
        self.load(work, browser.server.url("/page?work"))
        self.assertEqual(self.cookie_in(work), "who=work")
