"""Measure live background tabs and interactive DOM work on loopback pages.

Run scripts/run_e2e_tests.sh probe_workloads. The launch keeps the hidden
test window drawable but allows ordinary Chromium background scheduling for
inactive tabs. Use paired builds on an otherwise idle machine. CPU time and
energy are per-process macOS ledgers, not wall power. Memory is physical
footprint for the whole instance, including its helpers.
"""
from __future__ import annotations

import contextlib
import time

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now

TABLE = b"""<!doctype html><meta charset="utf-8"><title>Ledger</title>
<style>
  body { margin: 24px; font: 14px system-ui; }
  section { display:grid; grid-template-columns: 2fr 1fr 1fr 3fr; padding: 4px }
  section.alt { background: #e4ecfb }
  section.flag { font-weight: bold }
</style>
<h1>Ledger</h1><main></main>
<script>
const main = document.querySelector("main");
function replace(offset) {
  const frag = document.createDocumentFragment();
  for (let i = 0; i < 1000; i++) {
    const row = document.createElement('section');
    row.className = i % 2 ? 'row alt' : 'row';
    row.id = 'entry-' + ((i + offset) % 1000);
    for (const [kind, value] of [['name', 'Entry ' + (i + offset)], ['amount', i],
          ['balance', (i * 3.14).toFixed(2)], ['status', i % 2 ? 'New' : 'Open']]) {
      const field = document.createElement('span');
      field.className = kind;
      field.textContent = value;
      row.appendChild(field);
    }
    frag.appendChild(row);
  }
  main.replaceChildren(frag);
}
replace(0);
addEventListener('load', () => {
  const page = location.pathname.split('/').pop();
  fetch('/evt/' + page + '/load/' + (performance.timeOrigin + performance.now()), {cache:'no-store'});
});
async function exercise(count) {
  const work = [], frames = [];
  let previous;
  for (let i = 0; i < count; ++i) {
    const stamp = await new Promise(requestAnimationFrame);
    if (previous !== undefined) frames.push(stamp - previous);
    previous = stamp;
    const start = performance.now();
    if (i % 5 === 0) replace(i);
    else {
      for (let j = i % 3; j < main.childElementCount; j += 3) {
        const row = main.children[j];
        row.classList.toggle('flag');
        row.lastChild.textContent = 'Updated ' + i;
      }
    }
    // Include mutation observers through the next microtask checkpoint.
    await Promise.resolve();
    work.push(performance.now() - start);
  }
  return {work, frames, rows:main.childElementCount};
}
</script>"""


class WorkloadServer(Journal):
    def respond(self, host, path):
        if path.startswith("/ledger/"):
            return 200, "text/html", TABLE, {"Cache-Control": "no-store"}
        return super().respond(host, path)


class Workloads(Measurements):
    @contextlib.contextmanager
    def workload(self):
        with contextlib.closing(WorkloadServer()) as self.server:
            with contextlib.closing(Merlin(
                self.server, preferences=self.fixed_lists, throttle_inactive=True)) as self.m:
                time.sleep(2)
                yield

    def test_background(self):
        with self.workload():
            for i in range(20):
                self.load(i, i > 0)
            report(stage="background-live", n=20, **self.memory(3))
            start = self.sample()
            time.sleep(20)
            self.resources("background-rest", start, self.sample())
            report(stage="background-settled", n=20, **self.memory(0))
            delays = []
            for i in range(20):
                begin = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                delays.append(self.server.event(i, "vis", begin))
                time.sleep(.2)
            report(stage="background-revisit", switch=timings(delays), samples=delays,
                   requests=len(self.server.requests_to("/paper/")), **self.memory(3))
            self.assertEqual(len(self.server.requests_to("/paper/")), 20)

    def test_table(self):
        with self.workload():
            # Distinct site per tab, each with a retained 1,000-row list.
            for i in range(10):
                url = self.server.url(f"/ledger/{i}", f"ledger{i}.test")
                start = now()
                if i:
                    self.ok(self.m.shell_call("tabs.create", {"url": url}))
                else:
                    self.ok(self.m.browserctl("open", url=url, where="current"))
                self.server.event(i, "load", start)
            self.assertEqual(len(self.m.tabs()), 10)
            report(stage="table-live", n=10, **self.memory(4))
            self.m.eval("exercise(15)")
            time.sleep(.5)
            for i in range(3):
                start = self.sample()
                result = self.m.eval("exercise(100)")
                self.resources(f"table-cpu-{i}", start, self.sample())
                self.assertEqual(result["rows"], 1000)
                report(stage="table-update", iteration=i, update=timings(result["work"]),
                       total_work_ms=round(sum(result["work"]), 2), interval=timings(result["frames"]))
                time.sleep(.5)
            report(stage="table-rest", n=10, **self.memory(12))


class Hidden(Measurements):
    """Same hidden app, without the shell test switch that forces GPUI to draw.

    The macOS shell can park unused Metal drawables. These figures describe
    hidden windows and must be compared separately from visible page tests.
    """

    @contextlib.contextmanager
    def hidden(self):
        with contextlib.closing(Journal()) as self.server:
            with contextlib.closing(Merlin(
                self.server, preferences=self.fixed_lists, shell_api=False, throttle_inactive=True)) as self.m:
                time.sleep(2)
                yield

    def test_windows(self):
        with self.hidden():
            report(stage="hidden-blank", **self.memory(4))
            samples = []
            for n in range(2, 7):
                start = now()
                self.ok(self.m.command("window"))
                wait_until(lambda: len({t["window"] for t in self.m.tabs()}) == n, interval=.005)
                samples.append(round(now() - start, 2))
                time.sleep(.25)
            report(stage="hidden-windows", n=6, create=timings(samples), samples=samples, **self.memory(6))

    def test_sites(self):
        with self.hidden():
            for i in range(20):
                url = self.server.url(f"/paper/{i}", f"loaded{i}.test")
                start = now()
                self.ok(self.m.browserctl("open", url=url, where="tab" if i else "current"))
                self.server.event(i, "load", start)
                time.sleep(.15)
                if i in (0, 19):
                    report(stage="hidden-live", n=i + 1, **self.memory(4))
            # Read the kernel ledgers without any DevTools calls during the
            # two intervals. A hidden shell with the test API off can sleep.
            processes = self.m.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
            pid = next(p["id"] for p in processes if p["type"] == "browser")
            before = self.sample(pid)
            time.sleep(20)
            self.resources("hidden-settling", before, self.sample(pid))
            self.assertEqual(len(self.m.tabs()), 20)
            self.assertEqual(len(self.server.requests_to("/paper/")), 20)
            report(stage="hidden-rest", n=20, **self.memory(0))
            time.sleep(22)
            before = self.sample(pid)
            time.sleep(30)
            self.resources("hidden-quiet", before, self.sample(pid))
            report(stage="hidden-minute", n=20, **self.memory(0))
            self.assertEqual(len(self.m.tabs()), 20)
            self.assertEqual(len(self.server.requests_to("/paper/")), 20)
