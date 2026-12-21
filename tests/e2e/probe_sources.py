"""Measure memory retained by lazy script sources without forcing collection.

Use scripts/run_e2e_tests.sh probe_sources with the pinned Chromium tree.
These are locally served JavaScript files wrapped in uncalled functions to
model code that has loaded but is waiting to run. This is a Merlin test,
separate from the Speedometer benchmark that supplies the sample files.
"""
from __future__ import annotations

import contextlib
import gzip
import os
from pathlib import Path
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


SCRIPTS = (
    "editors/assets/longscript.js",
    "newssite/news-next/dist/_next/static/chunks/pages/index-*.js",
    "react-stockcharts/build/static/js/2.*.chunk.js",
    "perf.webkit.org/public/v3/bundled-scripts.js",
)
TABS = 10


class Scripts(Journal):
    def __init__(self):
        folder = Path(os.environ.get("CHROMIUM_SRC", "~/chromium/src")).expanduser()
        folder /= "third_party/speedometer/v3.1/resources"
        self.scripts = {}
        self.lengths = []
        for i, pattern in enumerate(SCRIPTS):
            path, = folder.glob(pattern)
            source = b"function section%d() {\n" % i + path.read_bytes() + b"\n}"
            self.lengths.append(len(source))
            self.scripts[f"/bundle/{i}"] = gzip.compress(b"chunks.push(" + source + b");", compresslevel=2)
        self.tags = b"<script>const chunks = [];</script>" + b"".join(
            b'<script src="%s"></script>' % url.encode() for url in self.scripts)
        super().__init__()

    def respond(self, host, path):
        if path in self.scripts:
            return 200, "text/javascript; charset=utf-8", self.scripts[path], {
                "Cache-Control": "max-age=3600", "Content-Encoding": "gzip",
            }
        status, kind, body, headers = super().respond(host, path)
        if path.startswith("/paper/"):
            body += self.tags
        return status, kind, body, headers


class Sources(Measurements):
    def test_sources(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Scripts()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(
                self.server, **self.local_profile, throttle_inactive=True)))
            time.sleep(2)
            loads, paints = [], []
            for i in range(TABS):
                load, paint = self.load(i, i > 0)
                loads.append(load)
                paints.append(paint)
                self.assertEqual(self.m.eval("chunks.length"), len(SCRIPTS))
                time.sleep(.15)
            report(stage="sources-live", n=TABS, source_bytes=sum(self.server.lengths) * TABS,
                   load=timings(loads), paint=timings(paints), **self.memory(4))
            before = self.sample()
            time.sleep(52)
            self.resources("sources-rest", before, self.sample())
            report(stage="sources-idle", n=TABS, **self.memory(0))
            elapsed, read, visible = [], [], []
            for i in range(TABS):
                begin = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                visible.append(self.server.event(i, "vis", begin))
                result = self.m.eval("""(() => {
                    const start = performance.now();
                    const text = chunks.map(fn => Function.prototype.toString.call(fn));
                    const duration = performance.now() - start;
                    const encoder = new TextEncoder();
                    const lengths = text.map(source => encoder.encode(source).length);
                    return {duration, lengths, read: performance.now() - start};
                })()""")
                self.assertEqual(result["lengths"], self.server.lengths)
                elapsed.append(result["duration"])
                read.append(result["read"])
            report(stage="sources-return", n=TABS, switch=timings(visible), restore=timings(elapsed),
                   read=timings(read), **self.memory(3))
            self.verify_sources()
            self.assertEqual(len(self.server.requests_to("/bundle/")), TABS * len(SCRIPTS))

    def verify_sources(self):
        # Inspect the actual source after every timing and footprint sample.
        # Transferring megabytes over DevTools would affect both measurements.
        pages = {p["url"]: p["targetId"] for p in self.m.cdp.pages()}
        expected = [gzip.decompress(body).removeprefix(b"chunks.push(").removesuffix(b");").decode()
                    for body in self.server.scripts.values()]
        for i in range(TABS):
            url = self.server.url(f"/paper/{i}", f"loaded{i}.test")
            session = self.m.cdp.session_for(pages[url])
            actual = self.m.eval("chunks.map(fn => Function.prototype.toString.call(fn))", session)
            self.assertTrue(actual == expected, f"source changed on tab {i + 1}")
