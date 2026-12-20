"""Measure memory after closing many live sites through the shell.

Each cycle keeps one document active at the end and reuses the same hostnames
and paths. Measure the effect of repeatedly filling and draining the tab strip
separately from growing a history database. Do not trigger garbage collection
or simulate pressure.
"""
from __future__ import annotations

import contextlib
import os
import time

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


class ClosedTabs(Measurements):
    def measure(self, name, delay):
        row = self.memory(delay)
        report(stage="cycle-" + name, **row)

    def launch_browser(self):
        return Merlin(self.server, preferences=self.fixed_lists, implicit_start=True, throttle_inactive=True)

    def test_return_to_one(self):
        count = int(os.environ.get("MERLIN_CYCLE_TABS", 50))
        cycles = int(os.environ.get("MERLIN_CYCLES", 3))
        self.assertGreaterEqual(count, 2)
        self.assertGreaterEqual(cycles, 1)
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Journal()))
            self.m = cleanup.enter_context(contextlib.closing(self.launch_browser()))
            time.sleep(2)
            self.load(0, False)
            url = self.server.url("/paper/0", "loaded0.test")
            first = self.m.snapshot()["tabs"][0]["id"]
            self.measure("initial", 8)
            for cycle in range(1, cycles + 1):
                times = [self.load(i, True) for i in range(1, count)]
                ids = [t["id"] for t in self.m.snapshot()["tabs"]]
                self.assertEqual(len(set(ids)), count)
                self.assertEqual(ids[0], first)
                self.assertEqual(len(self.m.tabs()), count)
                self.measure(f"full-{cycle}", 4)
                start = now()
                self.ok(self.m.shell_call("tabs.activate", {"tabId": first}))
                switch = self.server.event(0, "vis", start)
                closes = []
                for key in reversed(ids[1:]):
                    start = time.perf_counter_ns()
                    self.ok(self.m.shell_call("tabs.close", {"tabId": key}))
                    closes.append((time.perf_counter_ns() - start) / 1e6)
                wait_until(lambda: len(self.m.tabs()) == 1, message="only the original tab")
                self.assertEqual(self.m.active_tab()["url"], url)
                self.assertEqual(self.m.eval("document.querySelectorAll('article').length"), 64)
                self.assertEqual(len(self.server.requests_to("/paper/")), 1 + cycle * (count - 1))
                report(stage=f"cycle-times-{cycle}", tabs=count, close=timings(closes),
                       switch=switch, paint=timings([paint for _, paint in times]))
                self.measure(f"early-{cycle}", 5)
                self.measure(f"settled-{cycle}", 15)
            self.measure("minute", 40)
            self.assertEqual([t["id"] for t in self.m.snapshot()["tabs"]], [first])
            self.assertEqual(len(self.server.requests_to("/paper/")), 1 + cycles * (count - 1))
