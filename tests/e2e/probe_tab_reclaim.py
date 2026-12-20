"""Count delayed PartitionAlloc cleanups after a burst of tab switches.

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
