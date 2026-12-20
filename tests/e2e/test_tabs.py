"""Tabs, pins and splits, by key and by command."""

from __future__ import annotations

import json
import unittest

from merlin_e2e import MerlinTestCase


def renderer_count(browser):
    return sum(p["type"] == "renderer" for p in
               browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"])


class TabsTest(MerlinTestCase):
    def visibility(self, url: str) -> str:
        page = next(p for p in self.browser.cdp.pages() if p["url"] == url)
        return self.browser.eval("document.visibilityState",
                                 self.browser.cdp.session_for(page["targetId"]))

    def test_t_opens_a_new_tab(self) -> None:
        self.press("t")
        self.wait(lambda: len(self.browser.tabs()) == 2, "t to open a tab")
        self.wait(lambda: self.browser.tabs()[1]["active"], "the new tab to be active")

    def test_native_start_tabs_wait_for_real_navigation(self) -> None:
        before = renderer_count(self.browser)
        for _ in range(6):
            self.assertTrue(self.browser.shell_call("tabs.create")["ok"])
        self.wait(lambda: len(self.browser.tabs()) == 7, "the native start tabs")
        starts = self.browser.snapshot()["tabs"][1:]
        self.assertTrue(all(t["start"] and t["url"] == "about:blank" and not t["loading"] for t in starts))
        # Allow a spare renderer to warm up, but never one per start tab.
        self.assertLessEqual(renderer_count(self.browser), before + 1)
        self.browser.browserctl("focus", tab=2)
        url = self.server.url("/doc?first-navigation")
        self.assertTrue(self.browser.browserctl("open", url=url, where="current")["ok"])
        self.wait(lambda: self.server.requested("/doc?first-navigation"), "the first real request")
        self.wait(lambda: not self.browser.snapshot()["tabs"][1]["start"], "the first real paint")
        tab = self.browser.snapshot()["tabs"][1]
        self.assertEqual((tab["id"], tab["url"]), (starts[0]["id"], url))
        self.assertFalse(tab["canGoBack"])

    def test_cancelled_address_drafts_leave_start_tabs_rendererless(self) -> None:
        before = renderer_count(self.browser)
        for i in range(8):
            self.assertTrue(self.browser.shell_call("tabs.create")["ok"])
            url = self.server.url(f"/doc?draft{i}", f"draft{i}.test")
            reply = self.browser.shell_call("omnibox.query", {
                "queryId": f"draft{i}", "text": url, "preventInline": True,
            })
            self.assertTrue(reply["ok"], reply)
            self.assertTrue(self.browser.shell_call("omnibox.stop")["ok"])
        self.wait(lambda: len(self.browser.tabs()) == 9, "draft tabs")
        for i, tab in enumerate(self.browser.snapshot()["tabs"][1:]):
            self.assertTrue(tab["start"])
            self.assertFalse(tab["canGoBack"])
            self.assertFalse(tab["loading"])
            self.assertFalse(self.server.requested(f"/doc?draft{i}"))
        # One unassigned Chromium spare can appear at any time.
        self.assertLessEqual(renderer_count(self.browser), before + 1)

    def test_first_page_in_start_tab_loads_at_final_size(self) -> None:
        self.browser.open("/doc")
        self.wait(lambda: not self.browser.snapshot()["tabs"][0]["start"], "first document paint")
        # Don't wait for Start to draw. A fast local page can load before
        # the next GPUI snapshot, especially with a ready spare renderer.
        for i in range(5):
            self.assertTrue(self.browser.shell_call("tabs.create")["ok"])
            url = self.browser.open(f"/viewport?rapid={i}", f"screen{i}.test")
            self.wait(lambda: self.browser.active_tab()["url"] == url and
                      not self.browser.snapshot()["tabs"][-1]["start"], "Start overlay to lift")
            observed, settled = self.browser.eval("""new Promise(resolve =>
                requestAnimationFrame(() => requestAnimationFrame(() =>
                    resolve([window.sizes, [innerWidth, innerHeight]]))))""")
            self.assertGreater(min(settled), 100)
            self.assertTrue(observed)
            self.assertEqual(observed, [settled] * len(observed), f"load {i}")

    def test_address_draft_on_start_does_not_commit_a_navigation(self) -> None:
        self.assertTrue(self.browser.shell_call("tabs.create")["ok"])
        start = self.browser.snapshot()["tabs"][-1]
        self.assertTrue(start["start"])
        for i, text in enumerate(("", "fi", "field notes", "example.test/")):
            reply = self.browser.shell_call("omnibox.query", {
                "queryId": f"draft{i}", "text": text, "preventInline": True,
            })
            self.assertTrue(reply["ok"], reply)
        self.assertTrue(self.browser.shell_call("omnibox.stop")["ok"])
        draft = self.browser.snapshot()["tabs"][-1]
        self.assertEqual((draft["id"], draft["url"]), (start["id"], "about:blank"))
        self.assertTrue(draft["start"])
        self.assertFalse(draft["canGoBack"])

        url = self.server.url("/doc?typed")
        query = {"queryId": "typed", "text": url}
        self.assertTrue(self.browser.shell_call("omnibox.query", {**query, "preventInline": True})["ok"])
        self.assertTrue(self.browser.shell_call("omnibox.enter", {**query, "newTab": False})["ok"])
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the typed destination")
        self.wait(lambda: not self.browser.snapshot()["tabs"][-1]["start"], "first paint")
        page = self.browser.snapshot()["tabs"][-1]
        self.assertEqual(page["id"], start["id"])
        self.assertFalse(page["canGoBack"])

    def test_d_closes_the_tab_and_u_reopens_it(self) -> None:
        page = self.server.url("/page")
        doc = self.server.url("/doc")
        self.browser.browserctl("open", url=doc, where="background")
        self.wait(lambda: len(self.browser.tabs()) == 2, "a second tab")
        self.press("d")
        self.wait(lambda: [t["url"] for t in self.browser.tabs()] == [doc], "d to close /page")
        self.wait(lambda: self.browser.eval("document.readyState") == "complete", "doc to show")
        self.press("u")
        self.wait(lambda: page in [t["url"] for t in self.browser.tabs()], "u to reopen /page")

    def test_j_k_move_between_tabs(self) -> None:
        self.browser.browserctl("open", url=self.server.url("/doc"), where="tab")
        self.wait(lambda: len(self.browser.tabs()) == 2, "a second tab")
        self.browser.browserctl("focus", tab=1)
        self.wait(lambda: self.browser.tabs()[0]["active"], "the first tab")
        self.press("J")
        self.wait(lambda: self.browser.tabs()[1]["active"], "J to select the next tab")
        self.wait(lambda: self.browser.eval("document.readyState") == "complete", "doc to load")
        self.press("K")
        self.wait(lambda: self.browser.tabs()[0]["active"], "K to select the previous tab")

    def test_gp_pins_and_unpins(self) -> None:
        self.press("gp")
        self.wait(lambda: self.browser.tabs()[0]["pinned"], "gp to pin the tab")
        self.press("gp")
        self.wait(lambda: not self.browser.tabs()[0]["pinned"], "gp again to unpin it")

    def test_command_w_closes_the_page_of_the_only_pin(self) -> None:
        def snapshot():
            reply = self.browser.shell_call("window.snapshot")
            self.assertTrue(reply.get("ok"), reply)
            return reply["result"]

        self.browser.open("/icon-page?name=pinned")
        self.wait(lambda: snapshot()["tabs"][0].get("favicon"), "the pinned page's favicon to load")
        before = snapshot()
        tab = before["tabs"][0]
        icon = self.browser.shell_call("favicons.get", {"tabId": tab["id"]})
        self.assertTrue(icon.get("ok"), icon)
        self.assertTrue(icon["result"]["url"].startswith("data:image/png;base64,"))
        self.press("gp")
        self.wait(lambda: snapshot()["tabs"][0]["pinned"], "the tab to pin")
        self.press("<D-w>")

        asleep = self.wait(lambda: (s := snapshot())["tabs"][0]["discarded"] and s,
                           "the pin's page to unload")
        self.assertEqual(asleep["windowId"], before["windowId"])
        self.assertEqual(len(asleep["tabs"]), 2)
        pin, replacement = asleep["tabs"]
        self.assertEqual((pin["id"], pin["url"], pin["pinned"]), (tab["id"], tab["url"], True))
        self.assertEqual(pin["favicon"], tab["favicon"])
        self.assertEqual(self.browser.shell_call("favicons.get", {"tabId": pin["id"]}), icon)
        self.assertEqual(asleep["activeTabId"], replacement["id"])
        self.assertTrue(replacement["start"])

        reply = self.browser.shell_call("tabs.activate", {"tabId": tab["id"]})
        self.assertTrue(reply.get("ok"), reply)
        # The harness never gives the test app keyboard focus. Chromium loads
        # discarded contents when their tab is active in a focused window.
        self.wait(lambda: snapshot()["activeTabId"] == tab["id"], "the pin to be selectable again")
        self.assertEqual(snapshot()["tabs"][0]["url"], tab["url"])

    def test_sleep_respects_activity_and_keep_awake(self) -> None:
        first = self.browser.snapshot()["activeTabId"]
        self.assertFalse(self.browser.shell_call("tabs.sleep", {"tabId": first})["ok"])
        # A fresh background page has no form edits, sound or DevTools session.
        url = self.server.url("/doc?sleep")
        self.browser.browserctl("open", url=url, where="background")

        def background():
            return next((tab for tab in self.browser.snapshot()["tabs"] if tab["url"] == url and not tab["loading"]), None)

        tab_id = self.wait(background, "the background page to finish loading")["id"]
        self.assertTrue(self.browser.shell_call("tabs.keepAwake", {"tabId": tab_id, "awake": True})["ok"])
        self.assertTrue(background()["keepAwake"])
        self.assertFalse(self.browser.shell_call("tabs.sleep", {"tabId": tab_id})["ok"])
        self.assertTrue(self.browser.shell_call("tabs.keepAwake", {"tabId": tab_id, "awake": False})["ok"])
        self.wait(lambda: self.browser.shell_call("tabs.sleep", {"tabId": tab_id})["ok"], "the idle tab to accept sleep")
        self.wait(lambda: (tab := background()) and tab["discarded"], "the sleeping tab state")
        self.assertEqual(self.browser.snapshot()["activeTabId"], first)
        self.assertTrue(self.browser.shell_call("tabs.activate", {"tabId": tab_id})["ok"])
        self.assertEqual(self.browser.active_tab()["url"], url)

    def test_sleep_preserves_a_background_form(self) -> None:
        tab_id = self.browser.snapshot()["activeTabId"]
        self.browser.focus("t")
        self.press("note")
        self.wait(lambda: self.browser.eval("document.getElementById('t').value") == "note", "the edited field")
        # Detach the inspecting client so DevTools cannot protect this tab.
        session = self.browser.active_session()
        self.browser.cdp.call("Target.detachFromTarget", {"sessionId": session})
        self.browser.cdp.sessions = {key: live for key, live in self.browser.cdp.sessions.items() if live != session}
        self.browser.browserctl("open", url=self.server.url("/doc?form-parked"), where="tab")
        self.wait(lambda: self.browser.snapshot()["activeTabId"] != tab_id, "the edited tab to leave the foreground")
        self.assertFalse(self.browser.shell_call("tabs.sleep", {"tabId": tab_id})["ok"])
        self.assertTrue(self.browser.shell_call("tabs.activate", {"tabId": tab_id})["ok"])
        self.assertEqual(self.browser.eval("document.getElementById('t').value"), "note")

    def test_page_edge_follows_the_painted_document_after_fast_switches(self) -> None:
        m = self.browser

        def edge(red):
            state = m.snapshot()
            color = next(t.get("surface") for t in state["tabs"] if t["id"] == state["activeTabId"])
            if not color:
                return False
            r, g, b = (int(color[i:i + 2], 16) for i in (1, 3, 5))
            return (r > max(g, b) + 60) if red else (b > max(r, g) + 60)

        m.open("/edge?red")
        self.wait(lambda: edge(True), "the red header, independent of the white theme-color")
        self.assertTrue(m.shell_call("tabs.create", {})["ok"])
        m.open("/edge?blue", "blue.test")
        for n in (1, 2, 1, 2):
            self.assertTrue(m.browserctl("focus", tab=n)["ok"])
        self.wait(lambda: edge(False), "the selected tab's blue header")
        m.open("/edge?red", "red.test")
        self.wait(lambda: edge(True), "the replacement document's red header")

    def test_tab_switch_preview_fits_the_retina_card(self) -> None:
        m = self.browser
        m.open("/edge?blue")
        key = m.snapshot()["activeTabId"]
        self.wait(lambda: m.snapshot()["tabs"][0].get("surface"), "the first page to paint")
        url = self.server.url("/doc?second", "dest.test")
        self.assertTrue(m.browserctl("open", url=url, where="tab")["ok"])
        self.wait(lambda: m.active_tab()["url"] == url and m.eval("location.href") == url,
                  "the second document")

        def capture():
            return m.shell_call("tabs.thumbnail", {"tabId": key}).get("result")

        data = self.wait(capture, "the hidden page preview")
        self.assertTrue(data.startswith("data:image/jpeg;base64,"))
        width, height = m.eval("""(async () => {
            const image = new Image();
            image.src = URL;
            await image.decode();
            return [image.naturalWidth, image.naturalHeight];
        })()""".replace("URL", json.dumps(data)))
        self.assertTrue(0 < width <= 352 and 0 < height <= 220, (width, height))
        self.assertTrue(width == 352 or height == 220, (width, height))

    def test_ending_a_split_resamples_the_active_page_edge(self) -> None:
        m = self.browser
        url = self.server.url("/doc?edge")
        m.command(f"vsplit {url}")
        self.wait(lambda: m.active_tab()["url"] == url and m.snapshot().get("split"), "a split")
        self.wait(lambda: m.eval("document.readyState") == "complete", "the second document")
        tab_id = m.snapshot()["activeTabId"]
        session = m.active_session()

        def edge_is_red(red):
            color = next(t.get("surface") for t in m.snapshot()["tabs"] if t["id"] == tab_id)
            if not color:
                return False
            difference = int(color[1:3], 16) - int(color[5:7], 16)
            return difference > 30 if red else difference < -30

        m.eval("""document.body.innerHTML = '';
                  document.documentElement.style.background = '#152344';
                  document.body.style.cssText = 'background:#152344; margin:0; height:4000px'; true""", session)
        self.press("j")
        self.wait(lambda: edge_is_red(False), "blue edge before ending the split")
        # A page may repaint after its split changes with no navigation.
        # Keep the active tab the same to exercise the layout-only update.
        m.eval("""setTimeout(() => {
                    document.body.style.background = document.documentElement.style.background = '#CF3420';
                  }, 40); true""", session)
        m.command("only")
        self.wait(lambda: not m.snapshot().get("split"), "the split to close")
        self.assertEqual(m.snapshot()["activeTabId"], tab_id)
        self.wait(lambda: edge_is_red(True), "the red edge after ending the split")

    def test_vsplit_shows_two_pages(self) -> None:
        page = self.server.url("/page")
        doc = self.server.url("/doc")
        self.browser.command(f"vsplit {doc}")
        self.wait(lambda: len(self.browser.tabs()) == 2, "the split's second tab")
        self.wait(lambda: self.visibility(doc) == "visible", "the new half to show")
        split = self.browser.snapshot()
        other = next(t for t in split["tabs"] if t["id"] != split["activeTabId"])
        self.assertFalse(self.browser.shell_call("tabs.sleep", {"tabId": other["id"]})["ok"])
        self.assertFalse(other["discarded"])
        self.assertEqual(self.visibility(page), "visible", "both halves show at once")
        self.assertTrue(self.browser.tabs()[1]["active"], "the new half has focus")

        self.wait(lambda: self.browser.eval("document.readyState") == "complete", "doc to load")
        self.press("<C-w>w")
        self.wait(lambda: self.browser.tabs()[0]["active"], "Ctrl-W w to move to the other half")
        self.press("<C-w>o")
        self.wait(lambda: self.visibility(doc) == "hidden", "Ctrl-W o to end the split")
        self.assertEqual(len(self.browser.tabs()), 2, "ending a split keeps both tabs")

    def test_a_background_tab_is_hidden(self) -> None:
        doc = self.server.url("/doc")
        self.browser.browserctl("open", url=doc, where="background")
        self.wait(lambda: len(self.browser.tabs()) == 2, "a background tab")
        self.wait(lambda: any(p["url"] == doc for p in self.browser.cdp.pages()), "doc to load")
        self.assertEqual(self.visibility(doc), "hidden")
        self.assertTrue(self.browser.tabs()[0]["active"])


class StartWindowsTest(MerlinTestCase):
    def test_empty_windows_wait_for_their_first_destination(self) -> None:
        before = renderer_count(self.browser)
        for n in range(2, 6):
            self.browser.command("window")
            self.wait(lambda: len({t["window"] for t in self.browser.tabs()}) == n, "empty window")
        self.assertLessEqual(renderer_count(self.browser), before + 1)
        start = self.browser.snapshot()["tabs"][0]
        self.assertTrue(start["start"])
        self.assertFalse(start["canGoBack"])
        url = self.browser.open("/doc?first-window-load")
        self.wait(lambda: not self.browser.snapshot()["tabs"][0]["start"], "first window paint")
        page = self.browser.snapshot()["tabs"][0]
        self.assertEqual((page["id"], page["url"]), (start["id"], url))
        self.assertFalse(page["canGoBack"])


class SharedTabsTest(MerlinTestCase):
    shell_preferences = {"sharedTabs": "on", "warnBeforeClosingWindow": "off"}

    def test_shared_snapshot_keeps_native_group_order_and_local_pins(self) -> None:
        browser = self.browser

        def call(method, **args):
            reply = browser.shell_call(method, args)
            self.assertTrue(reply.get("ok"), reply)

        pin = browser.snapshot()["activeTabId"]
        call("tabs.pin", tabId=pin, pinned=True)
        urls = [self.server.url(f"/doc?shared={i}") for i in range(4)]
        for url in urls:
            call("tabs.create", url=url)
        self.wait(lambda: {t["url"] for t in browser.snapshot()["tabs"]} >= set(urls),
                  "four shareable pages")
        ids = {t["url"]: t["id"] for t in browser.snapshot()["tabs"]}
        call("tabs.group", tabId=ids[urls[0]], groupId=None, title="Research")
        group = browser.snapshot()["groups"][0]["id"]
        call("tabs.group", tabId=ids[urls[2]], groupId=group)
        native = [t["url"] for t in browser.tabs() if t.get("group") == "Research"]
        self.assertCountEqual(native, [urls[0], urls[2]])
        self.assertTrue(browser.snapshot()["tabs"][0]["pinned"])

        reply = browser.browserctl("open", url=self.server.url("/doc?owner=two"), where="window")
        self.assertTrue(reply.get("ok"), reply)

        def remote_snapshot():
            state = browser.snapshot()
            remote = [t for t in state["tabs"] if t.get("sharedFrom")]
            return (state, remote) if len(remote) == len(urls) else None

        state, remote = self.wait(remote_snapshot, "shared pages from the first window")
        self.assertNotIn(pin, [t["id"] for t in state["tabs"]])
        self.assertCountEqual([t["url"] for t in remote], urls)
        self.assertEqual([g["id"] for g in state["groups"]], [group])
        grouped = [i for i, t in enumerate(state["tabs"]) if t.get("group") == group]
        self.assertEqual(len(grouped), 2)
        self.assertEqual(grouped[1], grouped[0] + 1)
        self.assertEqual([state["tabs"][i]["url"] for i in grouped], native)
        browser.command("browser close-window")
        self.wait(lambda: len({t["window"] for t in browser.tabs()}) == 1, "one window")

    def test_shared_favicon_lookup_does_not_move_the_live_page(self) -> None:
        browser = self.browser
        page = browser.open("/icon-page?name=shared")
        source = self.wait(
            lambda: next((t for t in browser.snapshot()["tabs"] if t["url"] == page and t.get("favicon")), None),
            "source tab favicon")
        icon = browser.shell_call("favicons.get", {"tabId": source["id"]})
        self.assertTrue(icon.get("ok"), icon)
        self.assertTrue(icon["result"]["url"].startswith("data:image/png;base64,"))
        original = browser.active_session()
        browser.eval("globalThis.sharedProbe = 42", original)
        reply = browser.browserctl("open", url=self.server.url("/doc?other"), where="window")
        self.assertTrue(reply["ok"], reply)
        self.wait(lambda: len({t["window"] for t in browser.tabs()}) == 2, "second normal window")
        remote = self.wait(
            lambda: next((t for t in browser.snapshot()["tabs"] if t.get("sharedFrom") and t["url"] == page), None),
            "shared page in second window")
        self.assertEqual(browser.shell_call("favicons.get", {"tabId": remote["id"]}), icon)
        self.assertNotEqual(browser.snapshot()["activeTabId"], remote["id"])
        reply = browser.shell_call("tabs.activate", {"tabId": remote["id"]})
        self.assertTrue(reply.get("ok"), reply)

        def transferred():
            snapshot = browser.snapshot()
            return any(t["url"] == page and not t.get("sharedFrom") and t["id"] == snapshot["activeTabId"]
                       for t in snapshot["tabs"])

        self.wait(transferred, "active page transferred")
        self.assertEqual(browser.eval("sharedProbe", original), 42)
        browser.command("browser close-window")
        self.wait(lambda: len({t["window"] for t in browser.tabs()}) == 1, "closing the destination window")
        self.wait(lambda: any(t["url"] == page for t in browser.tabs()), "the shared page retained")
        self.assertEqual(browser.eval("sharedProbe", original), 42)


if __name__ == "__main__":
    unittest.main()
