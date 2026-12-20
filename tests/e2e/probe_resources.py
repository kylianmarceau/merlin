"""Measure Blink resource retention and lookups without forcing collection.

Use scripts/run_e2e_tests.sh probe_resources on both builds. A large
stylesheet workload simulates opening and closing many sets of app panels.
The script workload revisits many small scripts from the same origin. The
server counts actual transfers independently of in-memory and disk hits.
"""
from __future__ import annotations

import contextlib
import gzip
import time

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report
from probe_runtime import Measurements


PAGE = b"""<!doctype html><meta charset="utf-8"><title>Projects</title>
<h1>Projects</h1><main id="panel"></main>
<script>
let runs = 0;
async function applyPanels(kind, first, count) {
    const start = performance.now();
    const before = runs;
    const css = kind === 'sheet';
    for (let group = first; group < first + count; group += 6) {
        const tags = [], loaded = [];
        for (let i = group; i < Math.min(first + count, group + 6); ++i) {
            const tag = document.createElement(css ? 'link' : 'script');
            if (css) {
                tag.rel = 'stylesheet';
                tag.href = '/assets/sheet/' + i;
            } else {
                tag.src = '/assets/script/' + i;
            }
            loaded.push(new Promise((resolve, reject) => {
                tag.onload = resolve;
                tag.onerror = () => reject(new Error('load ' + i));
            }));
            tags.push(tag);
            document.head.appendChild(tag);
        }
        await Promise.all(loaded);
        if (css) {
            const style = getComputedStyle(document.getElementById('panel'));
            for (let i = group; i < group + tags.length; ++i) {
                if (style.getPropertyValue('--panel-' + i).trim() !== String(i)) return false;
            }
        }
        for (const tag of tags) tag.remove();
    }
    if (!css && runs - before !== count) return false;
    return performance.now() - start;
}
</script>"""


class Assets(PageServer):
    def __init__(self):
        # Distinct filenames for every panel. Compression keeps the server
        # and network small while Blink still parses real CSS rules.
        sheet = ''.join(f'.entry-{i} .child > .status{{color:rgb({i % 255},155,165);padding:4px 5px 5px 5px;}}\n'
                        for i in range(1024))
        self.styles = [gzip.compress((sheet + f'#panel{{--panel-{i}:{i};}}').encode(), compresslevel=2)
                       for i in range(360)]
        super().__init__()

    def respond(self, host, path):
        if path.startswith('/assets/sheet/'):
            number = int(path.split('/')[-1])
            return 200, "text/css", self.styles[number], {"Content-Encoding": "gzip", "Cache-Control": "max-age=3600"}
        if path.startswith('/assets/script/'):
            return 200, "text/javascript", b"++runs;", {"Cache-Control": "max-age=3600"}
        if path == '/projects':
            return 200, "text/html", PAGE, {"Cache-Control": "no-store"}
        return super().respond(host, path)


class Resources(Measurements):
    @contextlib.contextmanager
    def project(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Assets()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(
                self.server, preferences=self.fixed_lists, throttle_inactive=True)))
            self.m.open('/projects', 'workspace.test')
            self.m.eval("applyPanels('script', 5000, 6)")
            time.sleep(2)
            self.server.clear()
            yield

    def phase(self, stage, kind, first, count):
        def counters():
            return {p['pid']: p['cpu_ns'] for p in self.sample()['processes']}

        requested = len(self.server.requests_to('/assets/'))
        start = counters()
        elapsed = 0
        for offset in range(0, count, 60):
            loaded = self.m.eval(f"applyPanels('{kind}', {first + offset}, {min(count - offset, 60)})")
            self.assertIsNot(loaded, False, 'resources did not take effect')
            elapsed += loaded
        end = counters()
        cpu = sum(end[p] - start[p] for p in start.keys() & end.keys()) / 1e6
        report(stage=stage, n=count, wall_ms=round(elapsed, 2), cpu_ms=round(cpu, 2),
               requests=len(self.server.requests_to('/assets/')) - requested, **self.memory(.3))

    def test_inactive_styles(self):
        with self.project():
            report(stage="styles-start", **self.memory(0))
            self.phase("styles-active", "sheet", 0, 360)
            self.assertEqual(len(self.server.requests_to("/assets/sheet/")), 360)
            self.ok(self.m.shell_call("tabs.create", {"url": self.server.url('/doc', 'reading.test')}))
            wait_until(lambda: self.m.eval('location.hostname') == 'reading.test', message="foreground page")
            report(stage="styles-hidden", **self.memory(4))
            report(stage="styles-settled", **self.memory(40))
            self.ok(self.m.browserctl('focus', tab=1))
            wait_until(lambda: self.m.eval('location.hostname') == 'workspace.test', message="return to application")
            self.phase('styles-recent', 'sheet', 330, 30)
            self.phase('styles-earlier', 'sheet', 0, 30)
            self.assertEqual(len(self.server.requests_to('/projects')), 0)

    def test_script_reuse(self):
        with self.project():
            self.phase('scripts-load', 'script', 0, 1440)
            self.assertEqual(len(self.server.requests_to("/assets/script/")), 1440)
            for i in range(3):
                self.phase(f'scripts-repeat-{i}', 'script', 0, 1440)
