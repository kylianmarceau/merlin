"""Measure background cleanups and how memory pressure affects a spare renderer.

Run scripts/run_e2e_tests.sh probe_tab_reclaim. Uses real background
priorities, the browser's own trace and a fresh, isolated profile.
"""

from __future__ import annotations

import collections
import contextlib
import time

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report
from probe_runtime import Journal, Measurements, now


class Reclaim(Measurements):
    def test_only_critical_pressure_releases_the_spare(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Journal()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, implicit_start=True, throttle_inactive=True)))
            self.load(0, False)
            marker = self.m.eval("globalThis.merlinMarker = Math.random()")
            loaded = self.memory(5)
            report(stage="spare-live", **loaded)
            if loaded["renderers"] != 2:
                self.skipTest("requires one page and one spare process")
            for level, expected in (("moderate", 2), ("critical", 1)):
                self.m.cdp.call("Memory.simulatePressureNotification", {"level": level},
                                self.m.active_session())
                state = self.memory(1)
                report(stage="spare-" + level, **state)
                self.assertEqual(self.m.eval("merlinMarker"), marker)
                self.assertEqual(state["renderers"], expected)

            name = "BrowserRenderProcessHost.SpareRendererDispatchResult"
            histogram = self.m.cdp.call("Browser.getHistogram", {"name": name})["histogram"]
            # SpareRendererDispatchResult::kMemoryPressure in Chromium.
            self.assertTrue(any(b["low"] == 7 and b["count"] for b in histogram["buckets"]))
            elapsed, fcp = self.load(1, True)
            report(stage="spare-next", load=elapsed, fcp=fcp)
            self.ok(self.m.browserctl("focus", tab=1))
            self.assertEqual(self.m.eval("merlinMarker"), marker)
            self.assertEqual(len(self.server.requests_to("/paper/")), 2)

    def test_returning_to_the_foreground_cancels_pending_cleanup(self):
        with contextlib.closing(Journal()) as self.server:
            with contextlib.closing(Merlin(self.server, throttle_inactive=True)) as self.m:
                for i in range(4):
                    self.load(i, i > 0)
                time.sleep(2)
                cdp = self.m.cdp
                cdp.events.clear()
                cdp.call("Tracing.start", {"categories": "-*,memory,blink.user_timing", "transferMode": "ReportEvents"})
                try:
                    for turn in range(16):
                        i = turn % 4
                        start = now()
                        self.ok(self.m.browserctl("focus", tab=i + 1))
                        self.server.event(i, "vis", start)
                        if turn >= 12:
                            self.m.eval("performance.mark('MerlinTest.Active'); true")
                        time.sleep(.10)
                    # Cover Chromium's original ten-second delay as well as
                    # the shorter delay for stable background tabs.
                    time.sleep(11)
                finally:
                    cdp.call("Tracing.end")

                def collected():
                    cdp.call("Browser.getVersion")
                    return any(e["method"] == "Tracing.tracingComplete" for e in cdp.events)

                wait_until(collected, message="renderer cleanup trace")
                points = [p for e in cdp.events if e["method"] == "Tracing.dataCollected" for p in e["params"]["value"]]
                marks = sorted((p["ts"], p["pid"]) for p in points if p["name"] == "MerlinTest.Active")
                shown = {pid for _, pid in marks}
                self.assertEqual(len(shown), 4, marks)
                since, active = marks[-1]
                cleanups = collections.Counter(
                    p["pid"] for p in points if p["name"] == "Merlin.BackgroundReclaim"
                    and p["ph"] in ("B", "X") and p["ts"] > since and p["pid"] in shown)
                report(stage="reclaim", active=cleanups[active], background=sum(cleanups.values()) - cleanups[active])
                self.assertEqual(cleanups, {pid: 1 for pid in shown if pid != active})
                self.assertEqual(len(self.server.requests_to("/paper/")), 4)
