"""Measure memory after using ten separate local web apps and then revisiting them.

Run scripts/run_e2e_tests.sh probe_sites with the pinned Chromium tree.
The apps come from the Speedometer 3.1 checkout. This custom browsing
sequence does not run the benchmark driver or produce a Speedometer score.
"""
from __future__ import annotations

import contextlib
import json
import mimetypes
import os
from pathlib import Path
import time
from urllib.parse import unquote, urlsplit

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now

ROOT = (Path(os.environ.get("CHROMIUM_SRC", "~/chromium/src")).expanduser() /
        "third_party/speedometer/v3.1/resources").resolve()
NEWS = ("#navbar-dropdown-toggle", ("#navbar-navlist-us-link", "#navbar-navlist-world-link",
                                    "#navbar-navlist-politics-link"))
EDITOR = ("#create", ("#create", "#layout", "#long", "#layout", "#highlight", "#layout"))
TODO = (".new-todo", ())
PAGES = (
    ("newssite/news-next/dist/index.html#/home", NEWS),
    ("editors/dist/codemirror.html", EDITOR),
    ("charts/dist/chartjs.html", ("#prepare", ("#prepare", "#add-scatter-chart-button",
                                               "#open-tooltip", "#opaque-color"))),
    ("todomvc/architecture-examples/react-complex/dist/index.html#/home", TODO),
    ("todomvc/architecture-examples/angular-complex/dist/index.html", TODO),
    ("newssite/news-nuxt/dist/index.html", NEWS),
    ("charts/dist/observable-plot.html", ("#prepare", ("#prepare", "#reset", "#add-stacked-chart-button"))),
    ("todomvc/architecture-examples/vue-complex/dist/index.html", TODO),
    ("editors/dist/tiptap.html", EDITOR),
    ("todomvc/architecture-examples/svelte-complex/dist/index.html", TODO),
)


class LocalSites(Journal):
    def __init__(self):
        self.failures = []
        super().__init__()

    def respond(self, host, path):
        if path.startswith("/evt/"):
            return super().respond(host, path)
        url = unquote(urlsplit(path).path)
        if url == "/favicon.ico":
            return 204, "image/png", b"", {}
        file = (ROOT / url.lstrip("/")).resolve()
        if not file.is_relative_to(ROOT) or not file.is_file() or ".git" in file.parts:
            self.failures.append(url)
            return 404, "text/plain", b"", {}
        types = {".js": "text/javascript", ".mjs": "text/javascript", ".z": "application/octet-stream"}
        kind = types.get(file.suffix) or mimetypes.guess_type(str(file))[0] or "application/octet-stream"
        return 200, kind, file.read_bytes(), {"Cache-Control": "public,max-age=600"}


MEASURE = """((index) => {
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) return;
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const now = performance.timeOrigin + performance.now();
      fetch('/evt/' + index + '/vis/' + now, {cache:'no-store'});
    }));
  });
  const load = performance.getEntriesByType('navigation')[0].loadEventEnd;
  const paint = performance.getEntriesByName('first-contentful-paint')[0].startTime;
  return [performance.timeOrigin + load, performance.timeOrigin + paint];
})(INDEX)"""


class MultiSite(Measurements):
    def load_app(self, index, page, ready, actions):
        host = f"app{index}.test"
        url = self.server.url("/" + page, host)
        start = now()
        if index:
            self.ok(self.m.shell_call("tabs.create", {"url": url}))
        else:
            self.ok(self.m.browserctl("open", url=url, where="current"))
        session = wait_until(lambda: next((self.m.cdp.session_for(p["targetId"]) for p in self.m.cdp.pages()
                                          if urlsplit(p["url"]).hostname == host), None), message=host)
        condition = (f"location.hostname === {json.dumps(host)} && document.readyState === 'complete' && "
                     f"!!document.querySelector({json.dumps(ready)}) && "
                     "performance.getEntriesByName('first-contentful-paint').length > 0")
        wait_until(lambda: self.m.eval(condition, session), timeout=30, message=page)
        time.sleep(.17)
        load, paint = self.m.eval(MEASURE.replace("INDEX", str(index)), session)
        self.assertGreater(load, start)
        self.assertGreater(paint, start)
        for selector in actions:
            self.m.eval("""(async () => {
              document.querySelector(SELECTOR).click();
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            })()""".replace("SELECTOR", json.dumps(selector)), session)
        time.sleep(.11)
        return session, load - start, paint - start

    def test_sites(self):
        for page, _ in PAGES:
            self.assertTrue((ROOT / urlsplit(page).path).is_file(), f"Missing {page} in {ROOT}")
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(LocalSites()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, preferences=self.fixed_lists, implicit_start=True, throttle_inactive=True)))
            time.sleep(2)
            sessions, loads, paints = zip(*(self.load_app(i, page, *steps)
                                             for i, (page, steps) in enumerate(PAGES)))
            count = len(PAGES)
            self.assertFalse(self.server.failures)
            self.assertEqual(len(self.m.tabs()), count)
            report(stage="apps-live", n=count, load=timings(loads), paint=timings(paints), **self.memory(3))
            begin = self.sample()
            for stage, seconds in (("early", 15), ("later", 23), ("settled", 20)):
                time.sleep(seconds)
                seconds_elapsed = round((self.sample()["t"] - begin["t"]) / 1000)
                report(stage="apps-" + stage, elapsed_s=seconds_elapsed, **self.memory(0))
            self.resources("apps-cost", begin, self.sample())
            times = []
            for i, session in enumerate(sessions):
                start = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                times.append(self.server.event(i, "vis", start))
                ready, _ = PAGES[i][1]
                self.assertTrue(self.m.eval(f"!!document.querySelector({json.dumps(ready)})", session))
                time.sleep(.14)
            report(stage="apps-return", switch=timings(times), samples=times, **self.memory(3))
            self.assertFalse(self.server.failures)
