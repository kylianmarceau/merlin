"""The onboarding choices use the regular native browser services."""
import time
import unittest

from merlin_e2e import Merlin, PageServer, wait_until


class OnboardingBehaviorTests(unittest.TestCase):
    def launch(self, **shell_preferences):
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, shell_preferences=shell_preferences)
        self.addCleanup(browser.close)
        return browser, server

    def call(self, browser, method, args=None):
        reply = browser.shell_call(method, args)
        self.assertTrue(reply["ok"], reply)
        return reply.get("result")

    def test_import_retry_does_not_duplicate_native_data(self):
        browser, server = self.launch()
        page = server.url("/doc?imported")
        data = {
            "bookmarks": {"url": page, "title": "Imported fixture", "folders": ["Fixture"]},
            "history": {"url": page, "title": "Imported fixture", "time": time.time() - 300, "visits": 1},
            "tabs": {"url": page, "pinned": True},
        }
        for category, row in data.items():
            args = {"category": category, "entries": [row]}
            self.assertEqual(self.call(browser, "setup.importBatch", args), 1)
            self.assertEqual(self.call(browser, "setup.importBatch", args), 0)
        snapshot = browser.snapshot()
        self.assertEqual(sum(t["url"] == page and t["pinned"] for t in snapshot["tabs"]), 1)
        browser.restart()
        for category in ("bookmarks", "history"):
            self.assertEqual(self.call(browser, "setup.importBatch", {"category": category, "entries": [data[category]]}), 0)

    def test_import_defers_tab_loads_and_preserves_pin_upgrades(self):
        browser, server = self.launch()
        active = browser.snapshot()["activeTabId"]
        rows = [{"url": server.url(f"/page?deferred={i}"), "title": f"Saved {i}"} for i in range(19)]
        args = {"category": "tabs", "entries": rows + [dict(rows[4], pinned=True)]}
        self.assertEqual(self.call(browser, "setup.importBatch", args), 20)
        self.assertEqual(self.call(browser, "setup.importBatch", args), 0)
        snapshot = browser.snapshot()
        self.assertEqual(snapshot["activeTabId"], active)
        imported = [t for t in snapshot["tabs"] if "/page?deferred=" in t["url"]]
        self.assertEqual(len(imported), len(rows))
        self.assertTrue(all(t.get("deferredLoad") and not t["loading"] for t in imported))
        self.assertFalse(any(t["discarded"] for t in imported), "unopened tabs should not show as asleep")
        pinned = [t for t in imported if t["pinned"]]
        self.assertEqual([t["title"] for t in pinned], ["Saved 4"])
        self.assertFalse(server.requests_to("/page?deferred="))
        self.call(browser, "tabs.activate", {"tabId": pinned[0]["id"]})
        wait_until(lambda: server.requests_to("/page?deferred=4"), message="first activation loads the pin")
        self.assertEqual({r.path for r in server.requests_to("/page?deferred=")}, {"/page?deferred=4"})

    def test_search_choice_is_used_by_the_address_field_after_restart(self):
        browser, _ = self.launch()
        result = self.call(browser, "settings.set", {"key": "engine", "value": "kagi"})
        self.assertEqual(next(item for item in result["engines"] if item["id"] == result["engine"])["setupKey"], "kagi")
        browser.restart()
        result = self.call(browser, "settings.get")
        self.assertEqual(next(item for item in result["engines"] if item["id"] == result["engine"])["setupKey"], "kagi")

    def test_shared_tab_moves_as_the_same_live_page_and_survives_source_window_close(self):
        browser, server = self.launch(sharedTabs="on", warnBeforeClosingWindow="off")
        page = browser.open("/icon-page?name=shared")
        source = wait_until(
            lambda: next((t for t in browser.snapshot()["tabs"] if t["url"] == page and t.get("favicon")), None),
            message="source tab favicon")
        icon = self.call(browser, "favicons.get", {"tabId": source["id"]})
        self.assertTrue(icon)
        original = browser.active_session()
        browser.eval("globalThis.sharedProbe = 42", original)
        other = server.url("/doc?other")
        reply = browser.browserctl("open", url=other, where="window")
        self.assertTrue(reply["ok"], reply)
        wait_until(lambda: len({t["window"] for t in browser.tabs()}) == 2, message="second normal window")
        remote = wait_until(
            lambda: next((t for t in browser.snapshot()["tabs"] if t.get("sharedFrom") and t["url"] == page), None),
            message="shared page in second window")
        self.assertEqual(self.call(browser, "favicons.get", {"tabId": remote["id"]}), icon)
        self.assertNotEqual(browser.snapshot()["activeTabId"], remote["id"])
        self.call(browser, "tabs.activate", {"tabId": remote["id"]})
        wait_until(lambda: any(t["url"] == page and not t.get("sharedFrom") and
                               t["id"] == browser.snapshot()["activeTabId"] for t in browser.snapshot()["tabs"]),
                   message="active page transferred")
        self.assertEqual(browser.eval("sharedProbe", original), 42)
        browser.command("browser close-window")
        wait_until(lambda: len({t["window"] for t in browser.tabs()}) == 1, message="closing the destination window")
        wait_until(lambda: any(t["url"] == page for t in browser.tabs()), message="the shared page retained")
        self.assertEqual(browser.eval("sharedProbe", original), 42)

    def test_modified_links_follow_the_selected_shortcuts_after_restart(self):
        for name, modifier in (("shift", 8), ("option", 1)):
            with self.subTest(peek=name):
                browser, server = self.launch(peekModifier=name, groupLinkTabs="on")
                browser.restart()
                opener = browser.open("/hints")
                target = server.url("/one")
                session = browser.active_session()
                browser.click_link("#one", modifier, session)
                peek = wait_until(lambda: next((t for t in browser.cdp.targets()
                    if t["type"] == "other" and t["url"] == target), None), message=f"{name}-click Peek")
                self.assertEqual(browser.active_tab()["url"], opener)
                browser.press("<Esc>", browser.cdp.session_for(peek["targetId"]))
                wait_until(lambda: all(t["targetId"] != peek["targetId"] for t in browser.cdp.targets()),
                           message="Peek to close before clicking its opener")
                browser.click_link("#one", 4, session)  # Command-click
                def related_tabs():
                    return [tab for tab in browser.snapshot()["tabs"] if tab["url"] in (opener, target)]
                wait_until(lambda: len(related_tabs()) == 2, message="related background tab")
                source, linked = related_tabs()
                self.assertTrue(source.get("group"))
                self.assertEqual(linked.get("group"), source["group"])
                # One Merlin at a time: two instances of the same bundle ID
                # running at once (only the test runner starts them so) miss
                # the Option-click download hook under Chromium 159.
                browser.close()
