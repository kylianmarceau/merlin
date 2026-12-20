"""Measure request dispatch and paint when navigating between local sites.

scripts/run_e2e_tests.sh probe_navigation

Each destination has a separate hostname. The fixture takes 55 ms to
respond, and the redirect adds 25 ms. The final group has no artificial
delay. The timestamps cover navigation from the current page, distinct
from opening a new tab or submitting an address from an empty Start page.
"""
from __future__ import annotations

import contextlib
import json
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


class Network(Journal):
    def respond(self, host, path):
        if path.startswith(("/paper/", "/hop/")):
            i = int(path.rsplit("/", 1)[-1])
            self.events.setdefault((i, "request"), now())
            if path.startswith("/hop/"):
                time.sleep(.025)
                return 302, "text/plain", b"", {
                    "Location": self.url(f"/paper/{i}", f"dest{i}.test"), "Cache-Control": "no-store",
                }
            if i <= 36:
                time.sleep(.055)
        return super().respond(host, path)


class Navigation(Measurements):
    def test_links(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Network()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(self.server, throttle_inactive=True)))
            self.load(0, False)
            time.sleep(2)
            for batch, route in enumerate(("direct", "redirect", "anchor", "nearby")):
                request, load, paint = [], [], []
                for i in range(batch * 12 + 1, batch * 12 + 13):
                    kind = "hop" if route == "redirect" else "paper"
                    url = self.server.url(f"/{kind}/{i}", f"origin{i}.test")
                    if route == "anchor":
                        start = self.m.eval("""(() => {
                            const a = document.createElement('a');
                            a.href = URL;
                            document.body.append(a);
                            const start = performance.timeOrigin + performance.now();
                            a.click();
                            return start;
                        })()""".replace("URL", json.dumps(url)))
                    else:
                        start = now()
                        self.ok(self.m.browserctl("open", url=url, where="current"))
                    request.append(self.server.event(i, "request", start))
                    load.append(self.server.event(i, "load", start))
                    paint.append(self.server.event(i, "fcp", start))
                    time.sleep(.32)
                report(stage="links-" + route, n=len(paint), request=timings(request), load=timings(load),
                       paint=timings(paint), samples=paint, **self.memory(2))
            self.assertEqual(len(self.server.requests_to("/paper/")), 49)
            self.assertEqual(len(self.server.requests_to("/hop/")), 12)
