"""Measure a ten-tab mixed Chromium/WebKit session on clean relaunch.

MERLIN_E2E_DOMAIN_SUFFIX=mixed scripts/run_e2e_tests.sh probe_mixed_restore

The loopback pages report DOMContentLoaded. The E2E driver runs hidden, so
these times cover page readiness, not foreground-window or paint latency.
"""
from __future__ import annotations

import json
import statistics
import time

from test_webkit import WebKitCase


class MixedRestore(WebKitCase):
    def test_relaunch_and_activate_deferred_pages(self):
        browser = self.browser
        original = self.server.respond
        page = b"""<!doctype html><title>Mixed session</title><p>Restored fixture</p>
<script>addEventListener('DOMContentLoaded', () => {
  fetch('/mixed-ready' + location.search + '&ms=' + Date.now(), {cache: 'no-store'});
});</script>"""

        def serve(host, path):
            if path.startswith("/mixed?"):
                return 200, "text/html", page, {"Cache-Control": "no-store"}
            if path.startswith("/mixed-ready?"):
                return 204, "text/plain", b"", {}
            return original(host, path)

        self.server.respond = serve
        self.addCleanup(setattr, self.server, "respond", original)
        urls = []
        for index in range(10):
            webkit = index % 2 == 1
            host = "wk.localhost" if webkit else "localhost"
            url = self.server.url(f"/mixed?tab={index}", host)
            urls.append(url)
            reply = browser.browserctl("open", url=url, where="tab" if index else "current")
            self.assertTrue(reply["ok"], reply)
            requests = self.server.webkit_requests if webkit else self.server.chromium_requests
            self.wait(lambda: requests(f"/mixed-ready?tab={index}&"), f"fixture {index} DOM ready")
            self.wait(lambda: browser.active_tab()["url"] == url, f"tab {index} to become active")

        self.assertEqual([t["url"] for t in browser.tabs()], urls)
        # SessionService batches its writes. Give it the same interval used
        # by the clean-restart E2E regression before ending this process.
        time.sleep(1)
        launch_ms = 0

        def before_launch():
            nonlocal launch_ms
            self.server.clear()
            launch_ms = time.time_ns() / 1e6

        browser.restart(after_quit=before_launch)

        def ready_at(index):
            requests = self.server.webkit_requests(f"/mixed-ready?tab={index}&")
            return int(requests[0].path.split("&ms=")[1]) if requests else None

        foreground_ms = self.wait(lambda: ready_at(9), "restored active WebKit document") - launch_ms
        self.wait(lambda: browser.active_tab()["url"] == urls[-1], "restored WebKit tab identity")
        tabs = browser.tabs()
        self.assertEqual([t["url"] for t in tabs], urls)
        # Count main-document requests too, in case a load started without
        # yet reaching DOMContentLoaded. Check again before each activation.
        deferred = [1, 3, 5, 7]
        self.assertFalse(any(self.server.webkit_requests(f"/mixed?tab={i}") for i in deferred))
        timings = []
        for i in deferred:
            self.assertFalse(self.server.webkit_requests(f"/mixed?tab={i}"))
            start_ms = time.time_ns() / 1e6
            reply = browser.shell_call("tabs.activate", {"tabId": str(tabs[i]["id"])})
            self.assertTrue(reply["ok"], reply)
            timings.append(round(self.wait(lambda: ready_at(i), f"activate WebKit tab {i}") - start_ms, 1))
        print(json.dumps({"restored_tabs": len(tabs), "deferred_webkit_tabs": len(deferred),
                          "active_webkit_dom_ready_ms": round(foreground_ms, 1),
                          "activation_to_dom_ready_ms": timings,
                          "median_activation_ms": statistics.median(timings)}), flush=True)
