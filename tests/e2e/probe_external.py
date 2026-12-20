"""Time a fresh Merlin launch with one web URL already on the command line.

Run scripts/run_e2e_tests.sh probe_external on each assembled app. Timings
include Launch Services and exclude profile preparation and fixture setup.
The macOS filesystem cache remains warm across launches. A hidden startup
document may only start painting when its tab becomes visible. Measure that
transition separately from the request and load.
"""
from __future__ import annotations

import contextlib

from merlin_e2e import Merlin
from probe_efficiency import report
from probe_runtime import Journal, Measurements, now


class FirstLink(Merlin):
    def _launch(self, *urls):
        self.target_url = self.server.url("/paper/0", "loaded0.test")
        self.began = now()
        super()._launch(self.target_url)
        self.connected = now() - self.began


class External(Measurements):
    def test_external(self):
        # A newly assembled test copy can spend seconds in the OS loader on
        # its first invocation. Record it separately. Each launch, including
        # the following three, still gets a fresh profile.
        for run in range(4):
            with contextlib.ExitStack() as cleanup:
                self.server = cleanup.enter_context(contextlib.closing(Journal()))
                self.m = cleanup.enter_context(contextlib.closing(FirstLink(
                    self.server, preferences=self.fixed_lists, shell_preferences={"showBookmarks": "off"},
                    throttle_inactive=True)))
                request, load = (self.server.event(0, key, self.m.began) for key in ("request", "load"))
                hidden, origin = self.m.eval("[document.hidden, performance.timeOrigin]")
                navigation = origin - self.m.began
                if hidden:
                    # The harness launches via open -j. Select only our own
                    # DevTools target after recording the startup load.
                    page, = (p for p in self.m.cdp.pages() if p["url"] == self.m.target_url)
                    reveal = now()
                    self.m.cdp.call("Target.activateTarget", {"targetId": page["targetId"]})
                    timing = {"reveal_two_frames": self.server.event(0, "vis", reveal)}
                else:
                    timing = {"fcp": self.server.event(0, "fcp", self.m.began)}
                self.assertFalse(self.m.eval("document.hidden"))
                self.assertGreater(self.m.eval("innerWidth"), 100)
                self.assertEqual(self.m.active_tab()["url"], self.m.target_url)
                self.assertEqual(self.m.eval("document.querySelectorAll('article').length"), 64)
                self.assertEqual(len(self.m.tabs()), 1)
                self.assertEqual(len(self.server.requests_to("/paper/")), 1)
                self.assertFalse(self.m.snapshot()["tabs"][0]["canGoBack"])
                report(stage="external-url-repeat" if run else "external-url-first",
                       run=run, connected=round(self.m.connected, 2), navigation=round(navigation, 2),
                       navigation_to_request=round(request - navigation, 2),
                       request=request, load=load, request_to_load=round(load - request, 2),
                       initially_hidden=hidden, **timing, **self.memory(2))
