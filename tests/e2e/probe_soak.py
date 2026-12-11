"""Soak the shell: many tab opens, navigations, switches and closes, and
check that the browser process's memory stops growing.

MERLIN_APP=<assembled or packaged Merlin.app> scripts/run_e2e_tests.sh probe_soak
MERLIN_SOAK_CYCLES=120 ... for a longer run (default 60).

The shell draws in the browser process, so its leaks show in that process's
physical footprint (scripts/final_bench/probe.c). Each cycle opens five tabs
(each with its own favicon), switches through them, navigates the first
twice, then closes the rest. The addresses repeat (twenty of them), so
history doesn't grow with the run. Memory is read after a warm-up and then at
every tenth of the run. Caches fill early, so the gate is the slope of the
second half: it must stay under SLOPE_LIMIT MiB per hundred cycles.
"""
from __future__ import annotations

import json
import os
import statistics
import subprocess
import time

from merlin_e2e import MerlinTestCase, ROOT, wait_until

CYCLES = int(os.environ.get("MERLIN_SOAK_CYCLES", "60"))
# A directory for vmmap and heap summaries at the end of the run, named by its
# length: compare a short run's with a long one's to see what grows. (Taken
# mid-run, heap's pause breaks the DevTools connection.)
DETAIL = os.environ.get("MERLIN_SOAK_DETAIL")
WARM_UP = 10
TABS = 5
# MiB per hundred cycles in the run's second half.
SLOPE_LIMIT = 8.0
# The addresses the cycles visit, again and again.
URLS = 20


class Soak(MerlinTestCase):
    def footprint(self, probe, pid: int) -> float:
        samples = []
        for sample in range(3):
            if sample:
                time.sleep(0.5)
            data = json.loads(subprocess.check_output([str(probe), str(self.browser.app), str(pid)]))["processes"]
            samples.append(next(p["footprint"] for p in data if p["pid"] == pid) / 2**20)
        return statistics.median(samples)

    def detail(self, pid: int, when: str) -> None:
        if not DETAIL:
            return
        os.makedirs(DETAIL, exist_ok=True)
        for tool, args in (("vmmap", ["-summary"]), ("heap", ["-sortBySize"])):
            with open(os.path.join(DETAIL, f"{tool}-{when}.txt"), "w") as out:
                subprocess.run([tool, *args, str(pid)], stdout=out, stderr=subprocess.STDOUT, check=False)

    def cycle(self, n: int) -> None:
        m = self.browser
        for i in range(TABS):
            reply = m.browserctl("open", url=self.server.url(f"/icon-page?name=soak{(n * TABS + i) % URLS}"), where="tab")
            self.assertTrue(reply.get("ok"), reply)
        wait_until(lambda: len(m.tabs()) == TABS + 1, message="the cycle's tabs to open")
        for tab in range(1, TABS + 2):
            self.assertTrue(m.browserctl("focus", tab=tab).get("ok"))
        m.browserctl("focus", tab=1)
        # A fixed set of addresses: history and its in-memory index grow with
        # every new one, in Chromium, whatever the shell.
        m.open(f"/page?soak={n % URLS}")
        m.open(f"/doc?soak={n % URLS}")
        first = self.server.url(f"/doc?soak={n % URLS}")
        for page in list(m.cdp.pages()):
            if page["url"] != first:
                m.cdp.call("Target.closeTarget", {"targetId": page["targetId"]})
        wait_until(lambda: len(m.tabs()) == 1, message="the cycle's tabs to close")

    def test_memory_levels_off(self) -> None:
        m = self.browser
        probe = m.dir / "probe"
        subprocess.run(["xcrun", "clang", "-O2", str(ROOT / "scripts/final_bench/probe.c"), "-o", str(probe)],
                       check=True)
        m.open("/page")
        processes = m.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
        pid = next(p["id"] for p in processes if p["type"] == "browser")
        for n in range(WARM_UP):
            self.cycle(n)
        time.sleep(3)
        readings = [(0, self.footprint(probe, pid))]
        step = max(1, CYCLES // 10)
        started = time.monotonic()
        for n in range(1, CYCLES + 1):
            self.cycle(WARM_UP + n)
            if n % step == 0:
                time.sleep(3)
                readings.append((n, self.footprint(probe, pid)))
        self.detail(pid, f"{CYCLES}-cycles")
        half = [(n, mib) for n, mib in readings if n >= CYCLES // 2]
        xs, ys = [n for n, _ in half], [mib for _, mib in half]
        mean_x, mean_y = statistics.mean(xs), statistics.mean(ys)
        slope = sum((x - mean_x) * (y - mean_y) for x, y in half) / sum((x - mean_x) ** 2 for x in xs) * 100
        print(json.dumps({"cycles": CYCLES, "tabs_opened": CYCLES * TABS, "seconds": round(time.monotonic() - started),
                          "browser_MiB": [[n, round(mib, 1)] for n, mib in readings],
                          "second_half_MiB_per_100_cycles": round(slope, 2)}), flush=True)
        self.assertLess(slope, SLOPE_LIMIT, f"the browser process kept growing: {readings}")
