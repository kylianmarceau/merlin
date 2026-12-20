"""Measure memory and real back/forward cache hits across seven tabs.

Run with scripts/run_e2e_tests.sh probe_history. Each tab visits six
different sites, then traverses all five steps backwards and forwards.
A history navigation can reload from the HTTP cache. Count a restored
document only when pageshow.persisted is true.
"""
from __future__ import annotations

import collections
import contextlib
import time

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now

DEPTH = 6
TABS = 7


class HistoryServer(Journal):
    def respond(self, host, path):
        code, mime, body, headers = super().respond(host, path)
        if path.startswith("/paper/"):
            body += b"""<script>
            addEventListener('pageshow', event => {
              send(event.persisted ? 'hit' : 'miss');
              requestAnimationFrame(() => requestAnimationFrame(() => send('shown')));
            });
            </script>"""
            headers = {"Cache-Control": "private, max-age=60"}
        return code, mime, body, headers


class History(Measurements):
    def check_active(self, index):
        url = self.server.url(f"/paper/{index}", f"loaded{index}.test")
        self.assertEqual(self.m.active_tab()["url"], url)

    def navigate(self, dest, back):
        snapshot = self.m.snapshot()
        tab = next(t for t in snapshot["tabs"] if t["id"] == snapshot["activeTabId"])
        self.assertTrue(tab["canGoBack" if back else "canGoForward"])
        start = now()
        direction = "navigation.back" if back else "navigation.forward"
        self.ok(self.m.shell_call(direction, {"tabId": tab["id"]}))
        shown = self.server.event(dest, "shown", start)
        # HTTP requests may arrive in a different order from their timestamps.
        wait_until(lambda: any(self.server.events.get((dest, kind), 0) > start for kind in ("hit", "miss")),
                   message=f"pageshow for {dest}", interval=.003)
        hit = self.server.events.get((dest, "hit"), 0) > start
        show = self.server.event(dest, "hit" if hit else "miss", start)
        self.check_active(dest)
        return hit, show, shown

    def test_histories(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(HistoryServer()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, preferences=self.fixed_lists, implicit_start=True, throttle_inactive=True)))
            time.sleep(2)
            for i in range(TABS):
                for j in range(DEPTH):
                    index = i * DEPTH + j
                    start = now()
                    self.load(index, i > 0 and j == 0)
                    self.server.event(index, "shown", start)
                    self.check_active(index)
                    time.sleep(.135)
                if i == 0:
                    report(stage="history-first", depth=DEPTH, **self.memory(2))
            self.assertEqual(len(self.m.tabs()), TABS)
            report(stage="history-full", depth=DEPTH, tabs=TABS, **self.memory(3))
            begin = self.sample()
            time.sleep(23)
            self.resources("history-cost", begin, self.sample())
            report(stage="history-rest", **self.memory(0))

            stats = collections.defaultdict(list)
            for i in reversed(range(TABS)):
                end = (i + 1) * DEPTH - 1
                if i != TABS - 1:
                    start = now()
                    self.ok(self.m.browserctl("focus", tab=i + 1))
                    self.server.event(end, "vis", start)
                for distance in range(1, DEPTH):
                    stats[f"back-{distance}"].append(self.navigate(end - distance, True))
                    time.sleep(.14)
                for distance in range(1, DEPTH):
                    stats[f"forward-{distance}"].append(self.navigate(i * DEPTH + distance, False))
                    time.sleep(.14)
            for name, data in stats.items():
                hits, delays, shown = zip(*data)
                report(stage="history-" + name, n=len(data), hits=sum(hits), active=hits[0],
                       latency=timings(delays), shown=timings(shown))
            self.assertEqual(len(self.m.tabs()), TABS)
            report(stage="history-return", n=TABS, requests=len(self.server.requests_to("/paper/")),
                   **self.memory(4))
