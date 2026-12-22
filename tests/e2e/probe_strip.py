"""Measure the shell's work to add, select and close tabs in a large window.

Run scripts/run_e2e_tests.sh probe_strip. Trace the browser's own row counts
and encoded bytes. RPC times end at the command reply, before the next
frame may have drawn. Keep this separate from tab presentation latency.
"""
from __future__ import annotations

import contextlib
import time

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements


class Bulk(Measurements):
    @contextlib.contextmanager
    def trace_delivery(self):
        cdp = self.m.cdp
        points = []
        cdp.events.clear()
        cdp.call("Tracing.start", {"categories": "-*,browser", "transferMode": "ReportEvents"})
        try:
            time.sleep(.2)
            yield points
        finally:
            cdp.call("Tracing.end")

        def collected():
            cdp.call("Browser.getVersion")
            return next((e for e in cdp.events if e["method"] == "Tracing.tracingComplete"), None)

        done = wait_until(collected, message="shell delivery trace")
        self.assertFalse(done["params"].get("dataLossOccurred"))
        points.extend(p for e in cdp.events if e["method"] == "Tracing.dataCollected" for p in e["params"]["value"])

    def batch(self, stage, method, ids, *, burst=False):
        with self.trace_delivery() as points:
            before = self.sample()
            durations = []
            for key in ids:
                start = time.perf_counter()
                self.ok(self.m.shell_call(method, {"tabId": key} if key else {}))
                durations.append((time.perf_counter() - start) * 1000)
                if not burst:
                    # Let Chromium deliver the change before the next request.
                    time.sleep(.045)
            time.sleep(.2)
            after = self.sample()
        snapshots = [p for p in points if p["name"] == "Merlin.Shell.Snapshot" and p["ph"] in ("B", "X")]
        notifications = [p for p in points if p["name"] == "Merlin.Shell.Notify" and p["ph"] in ("B", "X")]
        self.assertGreater(len(snapshots), 0)
        self.assertGreater(len(notifications), 0)
        self.resources(stage + "-resources", before, after)
        report(stage=stage, n=len(durations), rpc_ms=timings(durations), rpc_total_ms=round(sum(durations), 3),
               snapshots=len(snapshots),
               rows=sum(s["args"]["rows"] for s in snapshots), bytes=sum(n["args"]["bytes"] for n in notifications),
               snapshot_ms=round(sum(p.get("dur", 0) for p in snapshots) / 1000, 3),
               # The host calls the Rust listener synchronously. Separate
               # decode and queue time from building the rows in Chromium.
               notify_ms=(round(sum(n["dur"] for n in notifications) / 1000, 3)
                          if all("dur" in n for n in notifications) else None),
               **self.memory(.3))

    def test_full_snapshots(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(PageServer()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, implicit_start=True, throttle_inactive=True)))
            count = 1
            for target in (16, 160, 480):
                for _ in range(count, target):
                    self.ok(self.m.shell_call("tabs.create"))
                count = target
                time.sleep(1)
                self.full_read(f"strip-read-{target}", target)
            ids = [t["id"] for t in self.m.snapshot()["tabs"]]
            self.ok(self.m.shell_call("tabs.group", {"tabId": ids[42], "groupId": None}))
            group = self.m.snapshot()["groups"][0]["id"]
            self.ok(self.m.shell_call("tabs.group", {"tabId": ids[-10], "groupId": group}))
            time.sleep(1)
            self.full_read("strip-read-grouped", count)

    def full_read(self, stage, count):
        expected = [t["id"] for t in self.m.snapshot()["tabs"]]
        self.assertEqual(len(expected), count)
        self.assertEqual(len(set(expected)), count)
        durations = []
        with self.trace_delivery() as points:
            for _ in range(24):
                start = time.perf_counter()
                rows = self.m.snapshot()["tabs"]
                durations.append((time.perf_counter() - start) * 1000)
                self.assertEqual([row["id"] for row in rows], expected)
        native = [p["dur"] / 1000 for p in points if p["name"] == "Merlin.Shell.Snapshot"
                  and p["ph"] == "X" and p["args"]["rows"] == count]
        self.assertGreaterEqual(len(native), len(durations))
        report(stage=stage, reads=len(durations), rpc_ms=timings(durations),
               snapshots=len(native), native_ms=timings(native))

    def test_web_snapshots(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(PageServer()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, implicit_start=True, throttle_inactive=True)))
            hosts = ("www.site.test", "xn--mnchen-3ya.test", "xn--80ak6aa92e.test", "ftp.site.test")
            for i in range(24):
                url = self.server.url(f"/doc?item={i}#notes", hosts[i % len(hosts)])
                if i:
                    self.ok(self.m.shell_call("tabs.create", {"url": url}))
                else:
                    self.ok(self.m.browserctl("open", where="current", url=url))
                wait_until(lambda: any(t["url"] == url and not t["loading"] and t["displayHost"]
                                       for t in self.m.snapshot()["tabs"]), message="tab to settle")
            time.sleep(1)
            self.full_read("strip-read-web", 24)

    def test_burst(self):
        """Send consecutive edits within a frame with one live document beside them."""
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Journal()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, implicit_start=True, throttle_inactive=True)))
            self.load(0, False)
            initial = self.m.snapshot()["activeTabId"]
            token = self.m.eval("window.burstToken = performance.timeOrigin")
            self.assertGreater(token, 0)
            self.batch("strip-burst-add", "tabs.create", [None] * 320, burst=True)
            state = self.m.snapshot()
            ids = [row["id"] for row in state["tabs"]]
            self.assertEqual(len(ids), 321)
            self.assertEqual(len(set(ids)), len(ids))
            self.assertEqual(ids[0], initial)
            self.assertEqual(state["activeTabId"], ids[-1])

            self.ok(self.m.shell_call("tabs.activate", {"tabId": initial}))
            self.batch("strip-burst-close", "tabs.close", ids[:0:-1], burst=True)
            final = self.m.snapshot()
            self.assertEqual([row["id"] for row in final["tabs"]], [initial])
            self.assertEqual(final["activeTabId"], initial)
            self.assertEqual(self.m.eval("window.burstToken"), token)
            self.assertEqual(self.m.eval("document.querySelectorAll('article').length"), 64)

    def test_tabs(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(PageServer()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, implicit_start=True, throttle_inactive=True)))
            report(stage="strip-start", **self.memory(4))

            def strip():
                return [tab["id"] for tab in self.m.snapshot()["tabs"]]

            initial = strip()
            self.assertEqual(len(initial), 1)
            self.batch("strip-add", "tabs.create", [None] * 80)
            self.assertEqual(len(strip()), 81)
            self.batch("strip-grow", "tabs.create", [None] * 80)
            all_ids = strip()
            self.assertEqual(len(set(all_ids)), 161)
            self.batch("strip-select", "tabs.activate", all_ids[2::2])
            self.assertEqual(strip(), all_ids)
            self.batch("strip-delete", "tabs.close", all_ids[1::2])
            self.assertEqual(strip(), all_ids[::2])
            self.batch("strip-close", "tabs.close", all_ids[:1:-2])
            self.assertEqual(strip(), initial)
            report(stage="strip-rest", **self.memory(26))
            self.assertEqual(strip(), initial)
