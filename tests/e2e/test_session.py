"""Session restore: after quitting, and after Merlin ends as a crash does (kill -9).

Chromium restores the last session at launch after a clean quit. After a
crash it doesn't, so as not to crash again, and asks instead; in Merlin the
shell asks ("Restore your tabs?"), since Chromium's bubble needs a window
Merlin doesn't have.
"""

from __future__ import annotations

import time
import unittest

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until


class EmptyLaunchTest(unittest.TestCase):
    def test_submitting_the_first_url_replaces_start(self) -> None:
        self.submit_first_url(.4)

    def test_immediate_enter_while_the_first_renderer_starts(self) -> None:
        self.submit_first_url(0)

    def submit_first_url(self, delay: float) -> None:
        server = PageServer()
        self.addCleanup(server.close)
        # Exercise the cold path even when a launch spare is available.
        browser = Merlin(server, implicit_start=True, extra_args=["--disable-features=MerlinWarmLaunchSpare"])
        self.addCleanup(browser.close)
        initial = wait_until(lambda: browser.snapshot()["tabs"], message="Start tab")
        url = server.url("/doc?submitted", "submitted.test")
        query = {"queryId": "edit", "text": url}
        reply = browser.shell_call("omnibox.query", {**query, "preventInline": True})
        self.assertTrue(reply["ok"], reply)
        if delay:
            time.sleep(delay)
        self.assertFalse(server.requested("/doc?submitted"))
        reply = browser.shell_call("omnibox.enter", {**query, "newTab": False})
        self.assertTrue(reply["ok"], reply)
        wait_until(lambda: not browser.snapshot()["tabs"][0]["start"], message="first Enter to paint")
        tab, = browser.snapshot()["tabs"]
        self.assertEqual((tab["id"], tab["url"]), (initial[0]["id"], url))
        self.assertFalse(tab["canGoBack"])

    def test_first_cancelled_url_expires_without_a_navigation(self) -> None:
        self.cancel_first_draft(False)

    def test_cancelled_letters_release_the_temporary_renderer(self) -> None:
        self.cancel_first_draft(True)

    def cancel_first_draft(self, letters: bool) -> None:
        server = PageServer()
        self.addCleanup(server.close)
        flags = ["--disable-features=MerlinWarmLaunchSpare"]
        if letters:
            flags.append("--enable-features=MerlinEarlyAddressIntent,MerlinPrepareFirstWebPreferences")
        browser = Merlin(server, implicit_start=True, extra_args=flags)
        self.addCleanup(browser.close)
        start = wait_until(lambda: browser.snapshot()["tabs"], message="Start tab")

        def renderers():
            return [p for p in browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
                    if p["type"] == "renderer"]

        initial = len(renderers())
        draft = "abandoned" if letters else server.url("/doc?abandoned", "abandoned.test")
        reply = browser.shell_call("omnibox.query", {"queryId": "edit", "text": draft, "preventInline": True})
        self.assertTrue(reply["ok"], reply)
        time.sleep(.5)
        self.assertLessEqual(len(renderers()), 1)
        self.assertTrue(browser.shell_call("omnibox.stop")["ok"])
        # Memory pressure may decline the spare entirely. Only a temporary
        # spare may be retired. Normal Chromium spares keep their lifetime.
        wait_until(lambda: len(renderers()) <= initial, timeout=16, interval=.25,
                   message="temporary renderer to expire")
        self.assertFalse(server.requested("/doc?abandoned"))
        tab = browser.snapshot()["tabs"][0]
        self.assertEqual((tab["id"], tab["url"]), (start[0]["id"], "about:blank"))
        self.assertTrue(tab["start"])
        self.assertFalse(tab["canGoBack"])

    def test_unused_launch_spare_expires_on_the_same_start_tab(self) -> None:
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, implicit_start=True, extra_args=[
            "--enable-features=MerlinWarmLaunchSpare,MerlinPrepareFirstWebPreferences",
        ])
        self.addCleanup(browser.close)
        start, = wait_until(lambda: browser.snapshot()["tabs"], message="Start tab")

        def renderers():
            return [p for p in browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
                    if p["type"] == "renderer"]

        # A device under pressure can reject the launch spare altogether.
        time.sleep(1)
        self.assertLessEqual(len(renderers()), 1)
        wait_until(lambda: not renderers(), timeout=12, interval=.25, message="unused launch spare to exit")
        tab, = browser.snapshot()["tabs"]
        self.assertEqual((tab["id"], tab["url"]), (start["id"], "about:blank"))
        self.assertTrue(tab["start"])
        self.assertFalse(tab["canGoBack"])

    def test_native_start_releases_startup_work(self) -> None:
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, implicit_start=True, extra_args=[
            "--enable-features=MerlinNativeStartIdle",
            "--disable-features=MerlinWarmLaunchSpare",
        ])
        self.addCleanup(browser.close)
        start, = wait_until(lambda: browser.snapshot()["tabs"], message="Start tab")
        self.assertTrue(start["start"])
        # A rendererless page will never report a paint. Give the usual
        # no-visible-page timer time to fire without any user navigation.
        completed, = wait_until(lambda: browser.cdp.call("Browser.getHistograms", {
            "query": "Startup.BrowserStartupCompleteReason",
        })["histograms"], timeout=15, interval=.25, message="startup to finish on native Start")
        self.assertEqual(completed["count"], 1)
        self.assertNotEqual(completed["sum"], 0, "startup hit the failsafe timeout")
        # Native Start has no renderer paint to time. The first-page profiler
        # must also release its startup reference before the first navigation.
        reason = "Startup.FirstWebContents.FinishReason"
        finish, = (h for h in browser.cdp.call("Browser.getHistograms", {"query": reason})["histograms"]
                   if h["name"] == reason)
        self.assertEqual((finish["count"], finish["sum"]), (1, 6))  # kAbandonNoInitiallyVisibleContent
        tab, = browser.snapshot()["tabs"]
        self.assertEqual((tab["id"], tab["start"], tab["url"]), (start["id"], True, "about:blank"))
        url = browser.open("/doc?after-idle", "first.test")
        wait_until(lambda: not browser.snapshot()["tabs"][0]["start"], message="page after idle")
        tab, = browser.snapshot()["tabs"]
        self.assertEqual((tab["id"], tab["url"], tab["canGoBack"]), (start["id"], url, False))

    def test_default_launch_opens_a_native_start_tab(self) -> None:
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, implicit_start=True)
        self.addCleanup(browser.close)
        start = wait_until(lambda: browser.snapshot()["tabs"], message="Start tab")
        self.assertEqual(len(start), 1)
        self.assertTrue(start[0]["start"])
        self.assertEqual(start[0]["url"], "about:blank")
        self.assertFalse(start[0]["canGoBack"])
        # A process can be ready for the first URL, but no additional
        # renderer should be needed to display the native Start page.
        renderers = [p for p in browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
                     if p["type"] == "renderer"]
        self.assertLessEqual(len(renderers), 1)
        url = browser.open("/doc?startup", "first.test")
        wait_until(lambda: not browser.snapshot()["tabs"][0]["start"], message="first page paint")
        tab = browser.snapshot()["tabs"][0]
        self.assertEqual((tab["id"], tab["url"]), (start[0]["id"], url))
        self.assertFalse(tab["canGoBack"])


class SessionWarmupCase(MerlinTestCase):
    def restart_visited_tabs(self) -> list[str]:
        paths = [f"/restore-probe?warm={i}" for i in range(8)]
        urls = [self.server.url(path, "restore.test") for path in paths]
        self.browser.open(paths[0], "restore.test")
        for url in urls[1:]:
            self.browser.browserctl("open", url=url, where="tab")
        self.wait(lambda: self.requested_pages() == set(paths), "all eight pages to load")
        self.wait(lambda: [t["url"] for t in self.browser.tabs()] == urls, "all pages to commit")
        self.wait(lambda: not any(t["loading"] for t in self.browser.snapshot()["tabs"]), "all eight loads to finish")
        self.assertEqual(self.browser.active_tab()["url"], urls[-1])
        self.browser.restart(after_quit=self.server.clear)
        self.wait(lambda: [t["url"] for t in self.browser.tabs()] == urls, "all eight entries restored")
        self.wait(lambda: paths[-1] in self.requested_pages(), "the active page to load")
        return paths

    def requested_pages(self) -> set[str]:
        return {r.path for r in self.server.requests_to("/restore-probe?warm=", "restore.test")}


class SessionWarmupTest(SessionWarmupCase):
    def test_restore_defers_cold_tabs_until_activation(self) -> None:
        paths = self.restart_visited_tabs()
        # The upstream loader runs in successive waves after the first page.
        time.sleep(7)
        loaded = self.requested_pages()
        self.assertLessEqual(len(loaded), 3, loaded)
        cold = next(path for path in paths if path not in loaded)
        self.browser.browserctl("focus", tab=paths.index(cold) + 1)
        self.wait(lambda: cold in self.requested_pages(), "the selected deferred page to load")
        self.assertEqual(self.browser.active_tab()["url"], self.server.url(cold, "restore.test"))


class MemorySaverOffTest(SessionWarmupCase):
    local_state = {"performance_tuning": {"high_efficiency_mode": {"state": 0}}}

    def test_restore_respects_memory_saver_opt_out(self) -> None:
        self.restart_visited_tabs()
        self.wait(lambda: len(self.requested_pages()) >= 4, "upstream session warmup", timeout=20)


class SessionRestoreTest(MerlinTestCase):
    def open_tabs(self) -> list[str]:
        """Three tabs, the first pinned, and a private window that must not come back."""
        urls = [self.server.url(f"/page?session={n}", "restore.test") for n in range(3)]
        self.browser.open("/page?session=0", "restore.test")
        for url in urls[1:]:
            self.browser.browserctl("open", url=url, where="tab")
        self.wait(lambda: [t["url"] for t in self.browser.tabs()] == urls, "the three tabs")
        self.browser.browserctl("focus", tab=1)
        self.browser.command("pin")
        self.wait(lambda: self.browser.tabs()[0]["pinned"], "the pin")
        self.browser.open_private_window(self.server.url("/page?session=private", "restore.test"))
        self.wait(lambda: self.browser.private_pages(), "the private window")
        # Chromium writes the session a couple of seconds after a change.
        time.sleep(3)
        return urls

    def shown(self) -> list[str]:
        return [t["url"] for t in self.browser.tabs()]

    def assert_restored(self, urls: list[str]) -> None:
        self.wait(lambda: all(url in self.shown() for url in urls), "the tabs from before")
        pinned = [t["url"] for t in self.browser.tabs() if t["pinned"]]
        self.assertEqual(pinned, urls[:1])
        self.assertFalse([p for p in self.browser.cdp.pages() if "session=private" in p["url"]],
                         "a private tab came back")

    def test_native_start_restores_after_quit(self) -> None:
        self.browser.open("/page?beside=start", "restore.test")
        self.assertTrue(self.browser.shell_call("tabs.create")["ok"])
        self.wait(lambda: len(self.browser.tabs()) == 2, "the native start tab")
        self.browser.restart()
        self.wait(lambda: len(self.browser.tabs()) == 2, "both restored tabs")
        self.assertEqual(self.shown()[0], self.server.url("/page?beside=start", "restore.test"))
        self.assertTrue(self.browser.snapshot()["tabs"][1]["start"])

    def test_quitting_restores_the_session(self) -> None:
        urls = self.open_tabs()
        self.browser.restart()
        self.assert_restored(urls)
        self.assertIsNone(self.browser.snapshot().get("prompt"), "a clean quit asks nothing")

    def test_after_a_crash_merlin_asks_and_restores(self) -> None:
        urls = self.open_tabs()
        self.browser.crash_and_restart()
        prompt = self.browser.prompt()
        self.assertEqual(prompt["title"], "Restore your tabs?")
        self.assertEqual([a["id"] for a in prompt["actions"]], ["dismiss", "restore"])
        # Nothing is restored until the person says so.
        self.assertFalse([u for u in urls if u in self.shown()])
        reply = self.browser.answer_prompt("restore")
        self.assertTrue(reply.get("ok"), reply)
        self.assert_restored(urls)
        self.assertIsNone(self.browser.snapshot().get("prompt"))

    def test_declining_after_a_crash_opens_nothing(self) -> None:
        urls = self.open_tabs()
        self.browser.crash_and_restart()
        reply = self.browser.answer_prompt("dismiss")
        self.assertTrue(reply.get("ok"), reply)
        time.sleep(1)
        self.assertFalse([u for u in urls if u in self.shown()])
        self.assertIsNone(self.browser.snapshot().get("prompt"))


if __name__ == "__main__":
    unittest.main()
