"""Measure typing and imports with isolated profiles and local pages on macOS.

Run scripts/run_e2e_tests.sh probe_efficiency. Compare several runs on the
same machine. CPU is percent of a core, footprint sums sampled processes,
and the macOS energy ledger covers process CPU energy only. Timings include
the test transport. These measurements do not measure screen presentation.
"""
import json
import math
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

from merlin_e2e import MerlinTestCase, wait_until


def timings(samples):
    return [round(statistics.median(samples), 3), round(sorted(samples)[math.ceil(len(samples) * .95) - 1], 3)]


def report(**data):
    print(json.dumps(data), flush=True)


class MeteredCase(MerlinTestCase):
    def setUp(self):
        super().setUp()
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.meter = Path(temp.name) / "meter"
        source = Path(__file__).resolve().parents[2] / "scripts/final_bench/probe.c"
        subprocess.run(["xcrun", "clang", "-O2", source, "-o", self.meter], check=True)
        processes = self.browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
        self.pid = next(p["id"] for p in processes if p["type"] == "browser")

    def sample(self):
        data = json.loads(subprocess.check_output([self.meter, self.browser.app, str(self.pid)]))
        return data["t"], {p["pid"]: p for p in data["processes"]}

    def rates(self, start):
        end, after = self.sample()
        seconds = (end - start[0]) / 1000
        before = start[1]
        common = after.keys() & before.keys()

        def rate(key):
            return sum(after[p][key] - before[p][key] for p in common) / seconds

        cpu_ns = after[self.pid]["cpu_ns"] - before[self.pid]["cpu_ns"]
        return dict(s=round(seconds, 3), browser_cpu=round(cpu_ns / seconds / 1e7, 2),
                    cpu=round(rate("cpu_ns") / 1e7, 2), cpu_mw=round(rate("energy_nj") / 1e6, 2),
                    idlew=round(rate("idle_wakeups"), 1), intw=round(rate("int_wakeups"), 1))


class Typing(MeteredCase):
    def test_typing(self):
        m = self.browser
        for count in (1, 20, 100):
            for _ in range(len(m.tabs()), count):
                m.cdp.call("Target.createTarget", {"url": "about:blank", "background": True})
            self.wait(lambda: len(m.tabs()) == count, "all background tabs", timeout=30)
            m.browserctl("focus", tab=1)
            m.open(f"/page?typing={count}")
            m.focus("t")
            session = m.active_session()
            m.press("x", session)
            time.sleep(3)
            before = m.snapshot()
            start = self.sample()
            time.sleep(2)
            rates = self.rates(start)
            report(tabs=count, stage="idle", rev=m.snapshot()["revision"] - before["revision"], **rates)
            for run in range(2):
                before = m.snapshot()
                samples = []
                start = self.sample()
                for _ in range(40):
                    then = time.perf_counter()
                    m.press("x", session)
                    samples.append(1000 * (time.perf_counter() - then))
                    time.sleep(max(0, .085 - (time.perf_counter() - then)))
                rates = self.rates(start)
                after = m.snapshot()
                value = m.eval('document.getElementById("t").value', session)
                self.assertEqual(value, "x" * (1 + (run + 1) * 40))
                report(tabs=count, stage="typing", pass_no=run, keys=40, length=len(value),
                       rev=after["revision"] - before["revision"], modal_same=after["modal"] == before["modal"],
                       roundtrip=timings(samples), **rates)
            samples = []
            for _ in range(80):
                then = time.perf_counter()
                snapshot = m.snapshot()
                samples.append(1000 * (time.perf_counter() - then))
            report(tabs=count, stage="snapshot", bytes=len(json.dumps(snapshot, separators=(",", ":"))), ms=timings(samples))


class Imports(MeteredCase):
    first_run = True

    def test_import(self):
        m = self.browser
        count = 100
        initial = m.snapshot()["activeTabId"]
        prefix = "/page?import="
        rows = [{"url": self.server.url(prefix + str(i)), "title": f"Saved {i}"} for i in range(count)]

        def footprint():
            processes = self.sample()[1].values()
            return sum(p["footprint"] for p in processes) / 2**20, sum(p["kind"] == "renderer" for p in processes)

        time.sleep(1)
        initial_mib, initial_renderers = footprint()
        started = time.monotonic()
        for i in range(0, count, 20):
            reply = m.shell_call("setup.importBatch", {"category": "tabs", "entries": rows[i:i + 20]})
            self.assertTrue(reply.get("ok"), reply)
            self.assertEqual(reply["result"], 20)
        import_ms = (time.monotonic() - started) * 1000
        snap = m.snapshot()
        snapshot_ms = (time.monotonic() - started) * 1000
        self.assertEqual(initial, snap["activeTabId"])
        imported = [t for t in snap["tabs"] if prefix in t["url"]]
        self.assertEqual(len(imported), count)
        time.sleep(3)
        final_mib, final_renderers = footprint()
        before = len(self.server.requests_to(prefix))
        deferred = sum(bool(t.get("deferredLoad")) for t in imported)
        report(stage="import", tabs=count, import_ms=round(import_ms, 2), through_snapshot_ms=round(snapshot_ms, 2),
               extra_renderers=final_renderers - initial_renderers, delta_mib=round(final_mib - initial_mib, 2),
               requests_after_3s=before, deferred=deferred)
        reply = m.shell_call("setup.finish")
        self.assertTrue(reply.get("ok"), reply)
        selected = next(t for t in imported if t["url"] == rows[-1]["url"])
        start = time.monotonic()
        reply = m.shell_call("tabs.activate", {"tabId": selected["id"]})
        self.assertTrue(reply.get("ok"), reply)
        wait_until(lambda: self.server.requests_to(prefix + str(count - 1)), interval=.002, message="selected request")
        to_request_ms = (time.monotonic() - start) * 1000
        wait_until(lambda: (snap := m.snapshot())["activeTabId"] == selected["id"] and
                  any(t["id"] == selected["id"] and not t["loading"] and not t.get("deferredLoad") for t in snap["tabs"]),
                  interval=.005, message="selected tab to stop loading")
        report(stage="selection", tabs=count, to_request_ms=round(to_request_ms, 2),
               to_load_stop_ms=round((time.monotonic() - start) * 1000, 2), total_requests=len(self.server.requests_to(prefix)))
        if deferred:
            self.assertEqual((deferred, before, len(self.server.requests_to(prefix))), (count, 0, 1))
