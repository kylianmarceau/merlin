"""Measure runtime costs on local pages with an isolated macOS profile.

Run scripts/run_e2e_tests.sh --allow-other-build probe_runtime separately for
each bundle. Timings are in ms, footprints in MiB, CPU in percent of one core.
Use the same display and power settings and let other builds finish first.
These probes report samples, with no machine-specific pass thresholds.
"""
from __future__ import annotations

import contextlib
import json
import statistics
import subprocess
import tempfile
import threading
import time
import unittest
from pathlib import Path

from merlin_e2e import ROOT, Merlin, PageServer, wait_until
from probe_efficiency import report, timings

PAGE = """<!doctype html><meta charset="utf-8"><title>Field notes</title>
<style>
  body { margin: 3em; font: 16px system-ui; }
  main { display: grid; grid-template-columns: repeat(8,1fr); gap:8px; }
  article { padding: 1em; background: #e2edf9; border-radius: 12px; }
</style>
<h1>Field notes</h1>
<main>CARDS</main>
""".replace("CARDS", "".join(
    f"<article>Note {i}<p>One entry from the summer field journal.</p></article>" for i in range(64)
)).encode()


def now():
    return time.time_ns() / 1e6


class Journal(PageServer):
    def __init__(self):
        self.events = {}
        self.gate = threading.Event()
        super().__init__()

    def respond(self, host, path):
        if path.startswith("/paper/"):
            index = int(path.split("/")[-1])
            self.events.setdefault((index, "request"), now())
            script = b"""<script>
            function send(kind, t = performance.now()) {
              fetch('/evt/KEY/' + kind + '/' + (performance.timeOrigin + t), {cache:'no-store'});
            }
            addEventListener('load', () => send('load'));
            document.addEventListener('visibilitychange', () => {
              if (!document.hidden) requestAnimationFrame(() => requestAnimationFrame(() => send('vis')));
            });
            new PerformanceObserver(list => {
              for (const e of list.getEntries()) if (e.name === 'first-contentful-paint') send('fcp', e.startTime);
            }).observe({type:'paint',buffered:true});
            </script>""".replace(b'KEY', str(index).encode())
            return 200, "text/html", PAGE + script, {"Cache-Control": "no-store"}
        if path.startswith("/evt/"):
            _, _, index, kind, stamp = path.split("/")
            self.events[int(index), kind] = float(stamp)
            return 204, "text/plain", b"", {}
        if path == "/stalled":
            return 200, "text/html", b'<title>Stalled</title><p>Article</p><img src="/hold">', {}
        if path == "/hold":
            self.gate.wait(40)
            return 204, "text/plain", b"", {}
        return super().respond(host, path)

    def event(self, i, name, start):
        wait_until(lambda: self.events.get((i, name), 0) > start, interval=.003, message=f"{i} {name}")
        return round(self.events[i, name] - start, 2)


class Measurements(unittest.TestCase):
    # A fresh profile checks for remote list changes after one minute. Keep
    # blocking enabled with the bundled rules in long local workloads.
    fixed_lists = {"merlin": {"adblock": {"updates": False}}}
    # Long local workloads must not time a fresh profile's first component
    # installs. Use this only in the throwaway loopback measurement profiles.
    local_profile = {"preferences": fixed_lists, "extra_args": ["--disable-component-update"]}

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.meter = Path(temp.name) / "meter"
        self.trace = Path(temp.name) / "startup.log"
        subprocess.run(["xcrun", "clang", "-O2", ROOT / "scripts/final_bench/probe.c", "-o", self.meter], check=True)

    @contextlib.contextmanager
    def launch(self, trace=False):
        with contextlib.closing(Journal()) as server:
            env = {"MERLIN_STARTUP_TRACE": str(self.trace)} if trace else {}
            with contextlib.closing(Merlin(server, extra_env=env)) as browser:
                self.m, self.server = browser, server
                time.sleep(1.7)
                yield

    def sample(self, pid=None):
        if pid is None:
            processes = self.m.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
            pid = next(p["id"] for p in processes if p["type"] == "browser")
        return json.loads(subprocess.check_output([self.meter, self.m.app, str(pid)]))

    def memory(self, settle=3):
        time.sleep(settle)
        samples = []
        for _ in range(3):
            processes = self.sample()["processes"]
            row = {k: sum(p["footprint"] for p in processes if k == "total" or p["kind"] == k) / 2**20
                   for k in ("total", "browser", "renderer", "gpu-process")}
            row["renderers"] = sum(p["kind"] == "renderer" for p in processes)
            samples.append(row)
            time.sleep(.2)
        return {k: round(statistics.median(r[k] for r in samples), 2) for k in samples[0]}

    def resources(self, stage, a, b):
        before, after = [{p["pid"]: p for p in sample["processes"]} for sample in (a, b)]
        stable = before.keys() & after.keys()

        def delta(name):
            return sum(after[pid][name] - before[pid][name] for pid in stable)

        # A change in core placement or clock speed can move CPU time and
        # energy in opposite directions. Count work for the same live PIDs.
        instructions = delta("instructions")
        counters = {}
        if instructions > 0:
            counters.update(instructions_m=round(instructions / 1e6, 3),
                            cycles_m=round(delta("cycles") / 1e6, 3),
                            pcore_instruction_pct=round(100 * delta("pinstructions") / instructions, 2))
        seconds = (b["t"] - a["t"]) / 1000
        report(stage=stage, elapsed_ms=round(seconds * 1000, 2), cpu_ms=round(delta("cpu_ns") / 1e6, 2),
               cpu_mj=round(delta("energy_nj") / 1e6, 2), wakeups=delta("int_wakeups"),
               cpu_percent=round(delta("cpu_ns") / seconds / 1e7, 3), cpu_mw=round(delta("energy_nj") / seconds / 1e6, 3),
               wakeups_s=round(delta("int_wakeups") / seconds, 2), idle_wakeups_s=round(delta("idle_wakeups") / seconds, 2),
               changed_processes=len(before.keys() ^ after.keys()), **counters)

    def cpu(self, stage, seconds):
        before = self.sample()
        time.sleep(seconds)
        after = self.sample()
        elapsed = (after["t"] - before["t"]) / 1000
        a, b = [{p["pid"]: p for p in snap["processes"]} for snap in (before, after)]

        def rate(key):
            return sum(b[i][key] - a[i][key] for i in a.keys() & b.keys()) / elapsed

        report(stage=stage, cpu=round(rate("cpu_ns") / 1e7, 2), cpu_mw=round(rate("energy_nj") / 1e6, 2),
               changed_processes=len(a.keys() ^ b.keys()), loading=self.m.snapshot()["tabs"][0]["loading"])

    def ok(self, response):
        self.assertTrue(response.get("ok"), response)

    def load(self, i, new_tab):
        url = self.server.url(f"/paper/{i}", f"loaded{i}.test")
        start = now()
        if new_tab:
            self.ok(self.m.shell_call("tabs.create", {"url": url}))
        else:
            self.ok(self.m.browserctl("open", url=url, where="current"))
        return self.server.event(i, "load", start), self.server.event(i, "fcp", start)

    @contextlib.contextmanager
    def presentation_trace(self, count):
        """Pair Chromium presentation feedback by process and trace ID."""
        cdp = self.m.cdp
        cdp.events.clear()
        readings = []
        cdp.call("Tracing.start", {"categories": "-*,latency", "transferMode": "ReportEvents"})
        try:
            time.sleep(.42)
            yield readings
            time.sleep(.4)
        finally:
            cdp.call("Tracing.end")

        def collected():
            cdp.call("Browser.getVersion")
            return next((e for e in cdp.events if e["method"] == "Tracing.tracingComplete"), None)

        done = wait_until(collected, message="tab presentation trace")
        self.assertFalse(done["params"].get("dataLossOccurred"))
        points = [p for e in cdp.events if e["method"] == "Tracing.dataCollected"
                  for p in e["params"]["value"] if p["name"] == "TabSwitching::Latency"]
        starts = {}
        for point in sorted(points, key=lambda p: p["ts"]):
            key = point["pid"], point["id"]
            if point["ph"] == "b":
                self.assertNotIn(key, starts)
                starts[key] = point
            elif point["ph"] == "e":
                self.assertIn(key, starts)
                start = starts.pop(key)
                measure = start["args"]["tab_switch_measurement"]
                readings.append((start["ts"], (point["ts"] - start["ts"]) / 1000,
                                 measure["result"], measure["tab_state"]))
        self.assertFalse(starts)
        self.assertEqual(len(readings), count)
        readings.sort()

    def presentation_metrics(self, readings):
        # A canceled switch can produce a very short trace span without
        # presenting anything. Report its status but exclude it from latency.
        samples = [duration for _, duration, result, _ in readings if result == "RESULT_SUCCESS"]
        self.assertTrue(samples, readings)
        return dict(successes=len(samples), failures=len(readings) - len(samples),
                    saved=sum(state == "STATE_WITH_SAVED_FRAMES" for _, _, _, state in readings),
                    ms=timings(samples), samples=samples)


class Runtime(Measurements):
    def test_implicit_start(self):
        # No explicit URL, a fresh profile with onboarding already complete.
        env = {"MERLIN_STARTUP_TRACE": str(self.trace)}
        with contextlib.closing(Journal()) as self.server:
            with contextlib.closing(Merlin(self.server, extra_env=env, implicit_start=True)) as self.m:
                report(stage="implicit-start", **self.memory(4))
                load, fcp = self.load(0, False)
                spare_first = self.m.cdp.call("Browser.getHistograms", {
                    "query": "Navigation.DelayedCurrentProcessInitByLaunchingSpareFirst",
                })["histograms"]
                # Older releases committed a Start navigation. Record that
                # difference here. EmptyLaunchTest guards the current behavior.
                report(stage="implicit-navigation", load=load, fcp=fcp, trace=self.trace.read_text(),
                       spare_first=sum(h["sum"] for h in spare_first),
                       can_go_back=self.m.snapshot()["tabs"][0]["canGoBack"])

    def test_first_enter(self):
        self.first_enter("first-enter", .4)

    def test_paste_enter(self):
        self.first_enter("paste-enter", 0)

    def first_enter(self, stage, delay):
        # The very first draft on a cold Start page has no previous page
        # to supply an already running Chromium spare.
        with contextlib.closing(Journal()) as self.server:
            with contextlib.closing(Merlin(self.server, implicit_start=True, throttle_inactive=True)) as self.m:
                time.sleep(2)
                text = self.server.url("/paper/0", "typed0.test")
                self.ok(self.m.shell_call("omnibox.query", {"queryId": "first", "text": text, "preventInline": True}))
                if delay:
                    time.sleep(delay)
                self.assertFalse(self.server.requested("/paper/0"))
                start = now()
                self.ok(self.m.shell_call("omnibox.enter", {"queryId": "first", "text": text, "newTab": False}))
                load = self.server.event(0, "load", start)
                fcp = self.server.event(0, "fcp", start)
                spares = self.m.cdp.call("Browser.getHistograms", {
                    "query": "BrowserRenderProcessHost.SpareRendererTaken.IsReady",
                })["histograms"]
                report(stage=stage, load=load, fcp=fcp,
                       taken=sum(h["count"] for h in spares), ready=sum(h["sum"] for h in spares),
                       can_go_back=self.m.snapshot()["tabs"][0]["canGoBack"])
                self.assertEqual(self.m.active_tab()["url"], text)

    def test_blank(self):
        with self.launch():
            report(stage="blank", n=1, **self.memory(1.8))
            samples = []
            for n in range(2, 21):
                start = now()
                self.ok(self.m.shell_call("tabs.create", {}))
                wait_until(lambda: len(self.m.tabs()) == n, interval=.002)
                samples.append(round(now() - start, 2))
                time.sleep(.14)
                if n in (10, 20):
                    report(stage="blank", n=n, create=timings(samples), samples=samples, **self.memory())
            fcp = []
            for i, tab in enumerate(self.m.snapshot()["tabs"][::-1][:6]):
                self.ok(self.m.shell_call("tabs.activate", {"tabId": tab["id"]}))
                time.sleep(.3)
                fcp.append(self.load(i, False)[1])
            report(stage="first-real", fcp=timings(fcp), samples=fcp)

    def test_loaded(self):
        with self.launch(trace=True):
            visits = []
            for i in range(20):
                visits.append(self.load(i, i > 0))
                if i in (0, 9):
                    report(stage="loaded", n=i + 1, **self.memory(1.8 if i == 0 else 3))
            self.assertEqual(len(self.m.tabs()), 20)
            loads, paints = zip(*visits)
            report(stage="loaded", n=20, load=timings(loads), fcp=timings(paints), samples=visits, **self.memory(2.8))
            switches = []
            for i in range(20):
                start = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                switches.append(self.server.event(i, "vis", start))
                time.sleep(.19)
            report(stage="switched", switch=timings(switches), samples=switches, **self.memory())

            def before_restart():
                nonlocal start
                start = now()
                self.server.clear()
                self.server.events.clear()

            self.m.restart(after_quit=before_restart)
            for wait in (2, 6, 14):
                time.sleep(max(0, wait - (now() - start) / 1000))
                events = self.server.events.copy()
                report(stage="restore", secs=wait, tabs=len(self.m.tabs()), loads=sum(k == "load" for _, k in events),
                       active_fcp=round(events[19, "fcp"] - start, 2) if (19, "fcp") in events else None,
                       requests=len(self.server.requests_to("/paper/")), **self.memory(0))
            report(stage="launch", trace=self.trace.read_text())

    def test_stalled(self):
        with self.launch():
            self.load(0, False)
            time.sleep(3)
            self.cpu("idle", 4)
            self.ok(self.m.browserctl("open", url=self.server.url("/stalled"), where="current"))
            try:
                wait_until(lambda: self.server.requested("/hold"))
                time.sleep(1)
                self.cpu("moving", 4)
                time.sleep(6)
                self.cpu("plateau", 5)
            finally:
                self.server.gate.set()
            time.sleep(3)
            self.cpu("finished", 4)

    def test_windows(self):
        self.open_windows("windows", lambda: self.m.browserctl("open", url="about:blank", where="window"))

    def test_start_windows(self):
        self.open_windows("start-windows", lambda: self.m.command("window"))

    def open_windows(self, stage, create):
        with self.launch(trace=True):
            report(stage=stage, n=1, **self.memory())
            samples = []
            for n in range(2, 7):
                start = now()
                self.ok(create())
                wait_until(lambda: len({t["window"] for t in self.m.tabs()}) >= n, interval=.003)
                samples.append(round(now() - start, 2))
                time.sleep(.5)
            report(stage=stage, n=6, create=timings(samples), samples=samples,
                   trace=self.trace.read_text(), **self.memory(4))

    def test_presentation(self):
        # Chrome's own tab switch start through presentation feedback.
        # Keep each rotation in a separate trace so IDs need no global ordering.
        with self.launch():
            for i in range(8):
                self.load(i, i > 0)
            time.sleep(1.7)
            for count in (4, 7):
                with self.presentation_trace(28) as readings:
                    for turn in range(28):
                        i = 8 - count + turn % count
                        start = now()
                        self.ok(self.m.browserctl("focus", tab=i + 1))
                        self.server.event(i, "vis", start)
                        time.sleep(.12)
                report(stage="presentation", n=count, **self.presentation_metrics(readings))

    def test_drafts(self):
        # Load a real page, then abandon URLs without navigating. Keep
        # the tabs open to distinguish retained processes from launch spikes.
        with self.launch():
            self.load(0, False)
            report(stage="drafts", n=0, **self.memory())
            for i in range(1, 11):
                self.ok(self.m.shell_call("tabs.create", {}))
                time.sleep(.25)
                for text in ("", "fo", "foo.test", "foo.test/path", ""):
                    self.ok(self.m.shell_call("omnibox.query", {
                        "queryId": f"draft{i}", "text": text, "preventInline": True,
                    }))
                    time.sleep(.1)
                self.ok(self.m.shell_call("omnibox.stop", {}))
                if i in (1, 5, 10):
                    report(stage="drafts", n=i, **self.memory(1))
            report(stage="drafts-settled", n=10, **self.memory(8))

    def test_enter(self):
        # The direct navigation probe bypasses the suggestion pipeline. Exercise
        # the ordinary shell query and Enter path separately, after warming up.
        with self.launch():
            self.load(0, False)
            time.sleep(2)
            creates, paints, early = [], [], 0
            for i in range(1, 13):
                begin = now()
                self.ok(self.m.shell_call("tabs.create", {}))
                wait_until(lambda: len(self.m.tabs()) == i + 1, interval=.002)
                creates.append(round(now() - begin, 2))
                time.sleep(.2)
                query = f"local{i}"
                text = self.server.url(f"/paper/{i}", f"typed{i}.test")
                self.ok(self.m.shell_call("omnibox.query", {"queryId": query, "text": text, "preventInline": True}))
                time.sleep(.4)
                start = now()
                self.ok(self.m.shell_call("omnibox.enter", {"queryId": query, "text": text, "newTab": False}))
                wait_until(lambda: (i, "fcp") in self.server.events, interval=.003, message="typed page paint")
                elapsed = self.server.events[i, "fcp"] - start
                if elapsed < 0:
                    early += 1
                else:
                    paints.append(round(elapsed, 2))
                self.assertEqual(self.m.active_tab()["url"], text)
                time.sleep(.2)
            report(stage="enter", create=timings(creates), early=early, samples=paints, fcp=timings(paints) if paints else None)
