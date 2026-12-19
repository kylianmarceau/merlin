"""Tabs the shell shows in WebKit.

A fixture host is routed to WebKit through the shell's engine preferences,
in the test bundle’s preferences domain (`MerlinShell.siteEngines`). WebKit resolves
hosts itself, without Chromium's --host-resolver-rules, so its fixtures are
on `*.localhost`, which macOS resolves to this Mac. The server tells WebKit's
requests from Chromium's by their user agent: Chromium's tab loads the
address too before the shell moves it off the site.
"""

from __future__ import annotations

import json
import time
import uuid
from pathlib import Path

from merlin_e2e import E2E_BUNDLE_ID, Merlin, MerlinTestCase, PageServer

# Where URLSession.shared would write if a request escaped the test copy's icon cache.
SHARED_CACHE = Path.home() / "Library/Caches" / E2E_BUNDLE_ID


def files_mentioning(folder: Path, text: str) -> list[Path]:
    """Files under `folder` whose bytes contain `text` (a cache's index names the URLs it keeps)."""
    needle = text.encode()
    found = []
    for path in folder.rglob("*") if folder.exists() else []:
        try:
            if path.is_file() and needle in path.read_bytes():
                found.append(path)
        except OSError:
            pass
    return found


class WebKitCase(MerlinTestCase):
    """A Merlin that shows `wk.localhost` and `wk2.localhost` in WebKit."""

    hosts = ("wk.localhost", "wk2.localhost")

    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        engines = {f"http://{host}:{cls.server.port}": "webkit" for host in cls.hosts}
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api,
                                 first_run=cls.first_run,
                                 shell_preferences={**cls.shell_preferences, "siteEngines": json.dumps(engines)})
        except BaseException:
            cls.server.close()
            raise

    def webkit_url(self, path: str, host: str = "wk.localhost") -> str:
        return self.server.url(path, host)

    def webkit_load(self, path: str, host: str = "wk.localhost"):
        """The request WebKit made for `path`, once it has made it."""
        return self.wait(lambda: next(iter(self.server.webkit_requests(path, host)), None),
                         f"WebKit to load {host}{path}")


class RoutingTest(WebKitCase):
    """A site the preferences open in WebKit shows there; Chromium keeps the tab, off the site."""

    def test_a_webkit_site_shows_in_webkit_and_chromium_steps_off_it(self) -> None:
        before = len(self.browser.tabs())
        url = self.webkit_url("/page?routed=1")
        self.browser.browserctl("open", url=url, where="tab")
        self.webkit_load("/page?routed=1")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the tab to show WebKit's page")
        self.assertEqual(len(self.browser.tabs()), before + 1, "one tab, in either engine")
        # Chromium's own page for the tab is no longer on the site.
        self.wait(lambda: not [p for p in self.browser.cdp.pages() if p["url"].startswith(self.webkit_url("/"))],
                  "Chromium's tab to leave the site")

    def test_explicit_download_retry_fetches_in_chromium(self) -> None:
        self.browser.browserctl("open", url=self.webkit_url("/set-cookie?download_session=webkit"), where="tab")
        self.webkit_load("/set-cookie?download_session=webkit")
        page = self.webkit_url("/page?download-retry")
        self.browser.browserctl("open", url=page, where="current")
        self.assertIn("download_session=webkit", self.webkit_load("/page?download-retry").cookie)
        self.wait(lambda: self.browser.active_tab()["url"] == page, "WebKit to own the tab")
        # The same fixture site has a different login in the Chromium store.
        self.browser.cdp.call("Storage.setCookies", {"cookies": [
            {"name": "download_session", "value": "chromium", "url": page}]})
        tab_id = self.browser.snapshot()["activeTabId"]
        download, _ = self.server.paced_download("webkit-retry.bin")
        self.addCleanup(download.drop)
        download.allow()
        path = "/paced/webkit-retry.bin"
        reply = self.browser.shell_call("downloads.retryWebKit", {"tabId": tab_id, "url": self.webkit_url(path)})
        self.assertTrue(reply["ok"], reply)
        output = self.browser.downloads / "webkit-retry.bin"
        self.wait(lambda: output.exists() and output.stat().st_size == len(download.body), "Chromium to save the retry")
        self.assertEqual(output.read_bytes(), download.body)
        requests = self.server.chromium_requests(path)
        self.assertTrue(requests)
        for request in requests:
            self.assertIn("download_session=chromium", request.cookie)
            self.assertNotIn("download_session=webkit", request.cookie)
        self.assertFalse(self.server.webkit_requests(path))
        self.assertEqual(self.browser.active_tab()["url"], page)

    def test_other_sites_stay_in_chromium(self) -> None:
        url = self.server.url("/page?chromium=1", "chromium.test")
        self.browser.browserctl("open", url=url, where="tab")
        self.wait(lambda: self.browser.active_tab()["url"] == url and self.server.chromium_requests("/page?chromium=1"),
                  "Chromium to load it")
        self.assertFalse(self.server.webkit_requests("/page?chromium=1"))


class PrivateSessionTest(WebKitCase):
    """WebKit's private session lasts as long as Chromium's: until the last private window closes."""

    def tearDown(self) -> None:
        self.browser.close_private_windows()

    def test_private_windows_open_together_share_sign_ins(self) -> None:
        self.browser.open_private_window(self.webkit_url("/set-cookie?shared=1"))
        self.webkit_load("/set-cookie?shared=1")
        self.browser.open_private_window(self.webkit_url("/check-shared"))
        self.assertIn("shared=1", self.webkit_load("/check-shared").cookie)

    def test_private_sessions_follow_the_originating_space_data(self) -> None:
        self.browser.open_private_window(self.webkit_url("/set-cookie?homeprivate=1"))
        self.webkit_load("/set-cookie?homeprivate=1")
        made = self.browser.shell_call("spaces.newData", {"name": "Private isolation"})
        self.assertTrue(made.get("ok"), made)
        data = made["result"]
        try:
            shown = self.browser.shell_call("spaces.showData", {"spaceId": "sprivatework", "data": data})
            self.assertTrue(shown.get("ok"), shown)
            self.wait(lambda: self.browser.shell_call("window.snapshot")["result"].get("data") == data,
                      "the Work window")
            before = {p["targetId"] for p in self.browser.cdp.pages()}
            self.browser.command("private")
            target = self.wait(lambda: next((p for p in self.browser.cdp.pages()
                                             if p["targetId"] not in before), None), "Work's private tab")
            session = self.browser.cdp.session_for(target["targetId"])
            self.browser.cdp.call("Page.navigate", {"url": self.webkit_url("/work-private-check")}, session)
            self.assertNotIn("homeprivate=1", self.webkit_load("/work-private-check").cookie)
            self.browser.cdp.call("Target.closeTarget", {"targetId": target["targetId"]})
        finally:
            reply = self.browser.shell_call("spaces.deleteData", {"data": data})
            self.assertTrue(reply.get("ok"), reply)
        self.browser.open_private_window(self.webkit_url("/home-private-again"))
        self.assertIn("homeprivate=1", self.webkit_load("/home-private-again").cookie)

    def test_last_private_window_ends_the_session(self) -> None:
        self.browser.open_private_window(self.webkit_url("/set-cookie?gone=1"))
        self.webkit_load("/set-cookie?gone=1")
        self.browser.open_private_window(self.webkit_url("/check-before"))
        self.assertIn("gone=1", self.webkit_load("/check-before").cookie)
        self.browser.close_private_windows()
        self.browser.open_private_window(self.webkit_url("/check-after"))
        self.assertNotIn("gone=1", self.webkit_load("/check-after").cookie)

    def test_normal_windows_never_see_private_cookies(self) -> None:
        self.browser.open_private_window(self.webkit_url("/set-cookie?secret=1", "wk2.localhost"))
        self.webkit_load("/set-cookie?secret=1", "wk2.localhost")
        self.browser.browserctl("open", url=self.webkit_url("/check-normal", "wk2.localhost"), where="tab")
        self.assertNotIn("secret=1", self.webkit_load("/check-normal", "wk2.localhost").cookie)


class IconTest(WebKitCase):
    """WebKit pages' icons are fetched apart: private ones leave nothing on disk, and no icon keeps a cookie."""

    def tearDown(self) -> None:
        self.browser.close_private_windows()

    @property
    def icon_cache(self) -> Path:
        return self.browser.webkit_folder / "WebKitIconsByProfile"

    def icon_fetch(self, name: str, host: str = "wk.localhost"):
        """WebKit's fetch of the icon (IconFetcher's URLSession; Chromium fetches its own page's icon too)."""
        return self.wait(lambda: next((r for r in self.server.requests_to(f"/icon/{name}.png", host)
                                       if "CFNetwork/" in r.user_agent), None),
                         f"the icon {name} to be fetched")

    def load_normal_icon(self, name: str, host: str = "wk.localhost") -> None:
        self.browser.browserctl("open", url=self.webkit_url(f"/icon-page?name={name}", host), where="tab")
        self.webkit_load(f"/icon-page?name={name}", host)
        self.icon_fetch(name, host)

    def test_normal_icons_are_cached_in_their_own_folder(self) -> None:
        name = f"normal-{uuid.uuid4().hex[:8]}"
        self.load_normal_icon(name)
        self.wait(lambda: files_mentioning(self.icon_cache, name), "the icon in WebKit's icon cache")
        self.assertEqual(files_mentioning(SHARED_CACHE, name), [], "an icon reached the app's shared URL cache")

    def test_forgetting_a_site_removes_only_its_icons(self) -> None:
        first, second = (f"forget-{n}-{uuid.uuid4().hex[:8]}" for n in (1, 2))
        self.load_normal_icon(first)
        self.load_normal_icon(second, "wk2.localhost")
        self.wait(lambda: files_mentioning(self.icon_cache, first) and files_mentioning(self.icon_cache, second),
                  "both icons cached")
        reply = self.browser.shell_call("privacy.clearData", {"site": "wk.localhost", "types": ["cache"], "since": 0})
        self.assertTrue(reply.get("ok"), reply)
        self.assertEqual(files_mentioning(self.icon_cache, first), [])
        self.assertTrue(files_mentioning(self.icon_cache, second))

    def test_private_icons_leave_nothing_on_disk(self) -> None:
        name = f"private-{uuid.uuid4().hex[:8]}"
        self.browser.open_private_window(self.webkit_url(f"/icon-page?name={name}"))
        self.webkit_load(f"/icon-page?name={name}")
        self.icon_fetch(name)
        # A normal page's icon after it: once that one is on disk, a private
        # icon written the same way would be too.
        after = f"after-{uuid.uuid4().hex[:8]}"
        self.load_normal_icon(after, "wk2.localhost")
        self.wait(lambda: files_mentioning(self.icon_cache, after), "the normal icon in WebKit's icon cache")
        time.sleep(1)
        self.assertEqual(files_mentioning(self.icon_cache, name), [])
        self.assertEqual(files_mentioning(SHARED_CACHE, name), [], "a private icon reached the app's shared URL cache")

    def test_icons_send_and_keep_no_cookies(self) -> None:
        first, second = (f"cookie-{n}-{uuid.uuid4().hex[:8]}" for n in (1, 2))
        self.load_normal_icon(first)
        # The icon's response set icon-<first>=1; a later icon from that host doesn't send it.
        self.browser.browserctl("open", url=self.webkit_url(f"/icon-page?name={second}"), where="tab")
        self.webkit_load(f"/icon-page?name={second}")
        self.assertEqual(self.icon_fetch(second).cookie, "")


class ClearDataTest(WebKitCase):
    """privacy.clearData, Merlin's Clear Browsing Data, clears Chromium's data and WebKit's together."""

    def clear(self, **args) -> None:
        reply = self.browser.shell_call("privacy.clearData", {"since": 0, "types": ["cookies"], **args})
        self.assertTrue(reply.get("ok"), reply)

    def chromium_cookie(self, host: str, path: str) -> str:
        """The Cookie header Chromium sends loading `path` from `host` (a Chromium site)."""
        self.browser.open(path, host)  # waits until it has loaded, so its cookie is kept
        return self.wait(lambda: next(iter(self.server.chromium_requests(path, host)), None),
                         f"Chromium to load {host}{path}").cookie

    def webkit_cookie(self, host: str, path: str) -> str:
        self.browser.browserctl("open", url=self.webkit_url(path, host), where="tab")
        return self.webkit_load(path, host).cookie

    def set_cookies(self) -> None:
        """c=1 on localhost and o=1 on other.test in Chromium; w=1 on wk and v=1 on wk2 in WebKit."""
        self.chromium_cookie("localhost", "/set-cookie?c=1")
        self.chromium_cookie("other.test", "/set-cookie?o=1")
        self.webkit_cookie("wk.localhost", "/set-cookie?w=1")
        self.webkit_cookie("wk2.localhost", "/set-cookie?v=1")
        self.assertIn("c=1", self.chromium_cookie("localhost", "/before"))
        self.assertIn("o=1", self.chromium_cookie("other.test", "/before"))
        self.assertIn("w=1", self.webkit_cookie("wk.localhost", "/before"))
        self.assertIn("v=1", self.webkit_cookie("wk2.localhost", "/before"))

    def test_clearing_cookies_clears_both_engines(self) -> None:
        self.set_cookies()
        self.clear()
        self.assertNotIn("c=1", self.chromium_cookie("localhost", "/after"))
        self.assertNotIn("o=1", self.chromium_cookie("other.test", "/after"))
        self.assertNotIn("w=1", self.webkit_cookie("wk.localhost", "/after"))
        self.assertNotIn("v=1", self.webkit_cookie("wk2.localhost", "/after"))

    def test_clearing_one_site_keeps_the_others(self) -> None:
        self.set_cookies()
        self.clear(site="wk.localhost")
        self.assertNotIn("w=1", self.webkit_cookie("wk.localhost", "/after-wk"))
        self.assertIn("v=1", self.webkit_cookie("wk2.localhost", "/after-wk"))
        self.assertIn("c=1", self.chromium_cookie("localhost", "/after-wk"))
        self.clear(site="other.test")
        self.assertNotIn("o=1", self.chromium_cookie("other.test", "/after-other"))
        self.assertIn("c=1", self.chromium_cookie("localhost", "/after-other"))
        self.assertIn("v=1", self.webkit_cookie("wk2.localhost", "/after-other"))

    def test_refusals(self) -> None:
        for args, error in (({"types": []}, "Choose what to clear"), ({"types": ["passwords"]}, "Unknown kind"),
                            ({"types": ["history"], "site": "other.test"}, "history"),
                            ({"types": ["cookies"], "site": "a b"}, "Invalid site")):
            reply = self.browser.shell_call("privacy.clearData", {"since": 0, **args})
            self.assertFalse(reply.get("ok"), reply)
            self.assertIn(error, reply.get("error", ""))

    def test_site_panel_forgets_the_site(self) -> None:
        self.set_cookies()
        self.browser.open("/page", "other.test")
        self.assertTrue(self.browser.shell_call("site.info").get("ok"))
        panel = self.wait(lambda: self.snapshot().get("prompt"), "the site panel")
        self.assertIn("forget", [a["id"] for a in panel["actions"]])
        self.answer(panel, "forget")
        confirm = self.wait(lambda: (p := self.snapshot().get("prompt")) and p["id"] != panel["id"] and p, "the confirmation")
        self.assertEqual(confirm["title"], "Forget other.test?")
        self.answer(confirm, "forget")
        self.wait(lambda: "o=1" not in self.chromium_cookie("other.test", f"/forgot-{time.monotonic()}"), "other.test forgotten")
        self.assertIn("c=1", self.chromium_cookie("localhost", "/after-forget"))

    def snapshot(self) -> dict:
        reply = self.browser.shell_call("window.snapshot")
        self.assertTrue(reply.get("ok"), reply)
        return reply["result"]

    def answer(self, prompt: dict, action: str) -> None:
        time.sleep(0.6)  # prompts ignore answers for their first half second
        reply = self.browser.shell_call("permissions.answer", {"promptId": prompt["id"], "actionId": action})
        self.assertTrue(reply.get("ok"), reply)


class PageIdentityTest(WebKitCase):
    """Native readers of a tab's page (browserctl, bookmarks, yank, workspaces,
    session restore) see the page WebKit shows, not Chromium's hidden one."""

    def setUp(self) -> None:
        # Give the shared reset a real Chromium target it can identify by URL.
        # WebKit pins park their backing target at about:blank and restored
        # spaces may contain several copies of the same visible address.
        if len(self.browser.tabs()) > 1 or self.browser.active_tab()["url"].startswith(self.webkit_url("/")):
            url = self.server.url(f"/page?identity-reset={time.monotonic_ns()}")
            reply = self.browser.browserctl("open", url=url, where="tab")
            self.assertTrue(reply.get("ok"), reply)
            self.wait(lambda: self.browser.active_tab()["url"] == url and
                      self.browser.eval("location.href") == url, "the new Chromium test tab")
        super().setUp()

    def show_in_webkit(self, path: str, host: str = "wk.localhost") -> str:
        """Opens `path` in a new tab, which the shell shows in WebKit; returns its address."""
        url = self.webkit_url(path, host)
        self.browser.browserctl("open", url=url, where="tab")
        self.webkit_load(path, host)
        self.wait(lambda: self.browser.active_tab()["url"] == url, "browserctl to see WebKit's address")
        return url

    def snapshot(self) -> dict:
        reply = self.browser.shell_call("window.snapshot")
        self.assertTrue(reply.get("ok"), reply)
        return reply["result"]

    def test_browserctl_sees_the_webkit_page(self) -> None:
        url = self.show_in_webkit("/page?identity=1")
        current = self.browser.browserctl("current")
        self.assertTrue(current["ok"], current)
        self.assertEqual(current["result"]["url"], url)
        self.assertIn(url, [t["url"] for t in self.browser.tabs()])

    def test_closing_a_webkit_pin_reloads_it_on_activation(self) -> None:
        path = "/page?closed-pin=1"
        url = self.show_in_webkit(path)
        tab_id = self.snapshot()["activeTabId"]
        for method, args in (("tabs.pin", {"pinned": True}), ("tabs.close", {})):
            reply = self.browser.shell_call(method, {"tabId": tab_id, **args})
            self.assertTrue(reply.get("ok"), reply)

        self.wait(lambda: (s := self.snapshot())["activeTabId"] != tab_id and
                  any(t["id"] == tab_id and t["pinned"] and t["discarded"] for t in s["tabs"]),
                  "the WebKit pin to close while the other tab becomes active")
        self.assertIn(url, [t["url"] for t in self.browser.tabs() if t["pinned"]])
        # The direct snapshot above can arrive before the shell's next frame,
        # when React sees the discard and closes the WebKit view.
        time.sleep(0.15)
        loads = len(self.server.webkit_requests(path))
        reply = self.browser.shell_call("tabs.activate", {"tabId": tab_id})
        self.assertTrue(reply.get("ok"), reply)
        self.wait(lambda: len(self.server.webkit_requests(path)) > loads, "the WebKit page to reload")

    def test_bookmark_saves_the_webkit_page(self) -> None:
        url = self.show_in_webkit("/page?bookmark=1")
        self.browser.command("bookmark")
        found = self.wait(lambda: [i for i in self.browser.shell_call("bookmarks.search", {"text": "bookmark=1"})
                                   .get("result", {}).get("items", []) if i.get("url") == url], "the bookmark")
        self.assertEqual(len(found), 1)

    def test_yank_copies_the_webkit_address(self) -> None:
        url = self.show_in_webkit("/page?yank=1")
        # The test instance leaves the system clipboard alone and says what it would copy.
        self.browser.command("yank url")
        self.wait(lambda: url in self.snapshot()["modal"]["message"], "the copied address")

    def test_page_commands_refuse_rather_than_act_on_the_hidden_page(self) -> None:
        self.show_in_webkit("/page?refuse=1")
        for line in ("hint", "find", "edit", "outline"):
            self.browser.command(line)
            self.wait(lambda: "Not available in WebKit tabs" in self.snapshot()["modal"]["message"], f":{line} to refuse")

    def test_inactive_saved_webkit_page_waits_for_activation(self) -> None:
        path = "/page?workspace-inactive=1"
        url = self.show_in_webkit(path)
        original = self.snapshot()["activeTabId"]
        foreground = self.server.url("/doc?foreground")
        self.browser.browserctl("open", url=foreground, where="tab")
        self.wait(lambda: self.browser.active_tab()["url"] == foreground, "the foreground tab")
        self.browser.command("space save inactive")
        saved = self.browser.workspace_dir / "inactive.json"
        self.wait(saved.exists, "the saved workspace")
        self.browser.command("space save other")
        self.server.clear()
        self.browser.command("space open inactive")
        self.wait(lambda: self.server.requests_to("/doc?foreground"), "restored foreground tab")
        restored = self.wait(lambda: next((t for t in self.snapshot()["tabs"]
                                           if t["url"] == url and t["id"] != original), None),
                             "the restored WebKit tab")
        self.assertTrue(restored.get("deferredLoad"), restored)
        self.assertFalse(restored["discarded"], "restored entries should not show as asleep")
        time.sleep(0.3)  # allow the shell to process the restored set of tabs
        self.assertFalse(self.server.webkit_requests(path))
        reply = self.browser.shell_call("tabs.activate", {"tabId": str(restored["id"])})
        self.assertTrue(reply.get("ok"), reply)
        self.webkit_load(path)
        self.browser.command("workspace delete other")
        self.browser.command("workspace delete inactive")

    def test_workspace_saves_and_restores_the_webkit_page(self) -> None:
        url = self.show_in_webkit("/page?workspace=1")
        self.browser.command("space save wk")
        path = self.browser.workspace_dir / "wk.json"
        saved = self.wait(lambda: path.exists() and json.loads(path.read_text()), "the workspace file")
        tab = next(t for t in saved["tabs"] if t["url"] == url)
        self.assertEqual(tab.get("engine"), "webkit")
        self.server.clear()
        # Saved again under another name, the space showing lets go of wk: opening it comes in as a space of its own.
        self.browser.command("space save other")
        self.browser.command("space open wk")
        self.wait(lambda: [t["url"] for t in self.browser.tabs()].count(url) == 2, "the restored space's WebKit tab")
        self.assertEqual(len({t["window"] for t in self.browser.tabs()}), 1)
        self.browser.command("workspace delete other")
        self.browser.command("workspace delete wk")


class UnopenedImportRestoreTest(WebKitCase):
    """Quit and restore a fresh session with both imports still unopened."""

    first_run = True

    def test_unopened_imports_wait_for_selection_after_restart(self) -> None:
        webkit, chromium = "/page?unopened=webkit", "/page?unopened=chromium"
        webkit_url, chromium_url = self.webkit_url(webkit), self.server.url(chromium)
        reply = self.browser.shell_call("setup.importBatch", {
            "category": "tabs", "entries": [{"url": webkit_url}, {"url": chromium_url}],
        })
        self.assertEqual(reply.get("result"), 2, reply)
        reply = self.browser.shell_call("setup.finish")
        self.assertTrue(reply.get("ok"), reply)
        foreground = self.browser.open("/page?restart-foreground")
        time.sleep(1)  # the session is written on its own schedule
        self.assertFalse(self.server.requests_to("/page?unopened="))
        self.browser.restart(after_quit=self.server.clear)
        # A session restore can use the HTTP cache. Check the actual document.
        self.wait(lambda: self.browser.active_tab()["url"] == foreground and
                  self.browser.eval("location.href + ' ' + document.readyState") == f"{foreground} complete",
                  "the foreground document to return")
        tabs = {t["url"]: t for t in self.browser.snapshot()["tabs"]}
        self.assertFalse(self.server.requests_to("/page?unopened="))

        def activate(url: str) -> None:
            tab = tabs[url]
            self.assertTrue(tab.get("deferredLoad"), tab)
            self.assertFalse(tab["discarded"], tab)
            reply = self.browser.shell_call("tabs.activate", {"tabId": tab["id"]})
            self.assertTrue(reply.get("ok"), reply)

        activate(webkit_url)
        self.webkit_load(webkit)
        self.assertFalse(self.server.requests_to(chromium))
        activate(chromium_url)
        self.wait(lambda: self.server.chromium_requests(chromium), "Chromium to load the selected tab")


class SessionRestoreTest(WebKitCase):
    """A WebKit tab comes back in WebKit, at its own address, when Merlin starts again."""

    def test_quit_and_restore(self) -> None:
        background = self.webkit_url("/page?background-restore=1")
        self.browser.browserctl("open", url=background, where="tab")
        self.webkit_load("/page?background-restore=1")
        self.wait(lambda: self.browser.active_tab()["url"] == background, "the background tab metadata")
        url = self.webkit_url("/page?restore=1")
        self.browser.browserctl("open", url=url, where="tab")
        self.webkit_load("/page?restore=1")
        self.wait(lambda: url in [t["url"] for t in self.browser.tabs()], "browserctl to see WebKit's address")
        time.sleep(1)  # the session is written on its own schedule
        self.server.clear()
        self.browser.restart()
        self.webkit_load("/page?restore=1")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the restored active tab")
        tab = self.wait(lambda: next((t for t in self.browser.tabs() if t["url"] == background), None),
                        "the background tab's saved address")
        self.assertFalse(self.server.webkit_requests("/page?background-restore=1"))
        reply = self.browser.shell_call("tabs.activate", {"tabId": str(tab["id"])})
        self.assertTrue(reply.get("ok"), reply)
        self.webkit_load("/page?background-restore=1")


class NavigationTest(WebKitCase):
    """Which engine shows a tab follows where the person sends it, and pop-ups keep their opener."""

    def test_a_navigation_the_person_starts_shows_even_on_the_page_befores_site(self) -> None:
        # Chromium's tab is on localhost; the WebKit page is shown over it.
        self.browser.open("/page?before=1")
        url = self.webkit_url("/page?shown=1")
        self.browser.browserctl("open", url=url, where="current")
        self.webkit_load("/page?shown=1")
        self.wait(lambda: self.browser.active_tab()["url"] == url, "the WebKit page")
        # browserctl, like the address field or a bookmark, goes to the page before's site (M16).
        after = self.server.url("/page?after=1")
        self.browser.browserctl("open", url=after, where="current")
        self.wait(lambda: self.browser.active_tab()["url"] == after, "Chromium's page to show")

    def test_a_same_site_popup_keeps_its_opener(self) -> None:
        before = len(self.browser.tabs())
        self.browser.browserctl("open", url=self.webkit_url("/opener-page"), where="tab")
        report = self.webkit_load("/opener-report")
        self.assertEqual(report.path, "/opener-report?title=Opener")
        self.assertEqual(len(self.browser.tabs()), before + 1, "the pop-up opened a tab")

    def test_a_same_site_popup_moving_to_another_site_becomes_a_tab(self) -> None:
        target = self.webkit_url("/popup-destination", "wk2.localhost")
        self.browser.browserctl("open", url=self.webkit_url("/opener-page?open=/popup-moved"), where="tab")
        self.wait(lambda: any(tab["url"] == target for tab in self.browser.tabs()), "the destination site's tab")

    def test_another_sites_window_opens_as_a_tab(self) -> None:
        before = len(self.browser.tabs())
        target = self.webkit_url("/page?other=1", "wk2.localhost")
        self.browser.browserctl("open", url=self.webkit_url(f"/opener-page?open={target}"), where="tab")
        self.webkit_load("/page?other=1", "wk2.localhost")
        self.wait(lambda: len(self.browser.tabs()) == before + 2, "the other site's tab")
