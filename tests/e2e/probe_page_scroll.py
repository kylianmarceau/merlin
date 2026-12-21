"""Measure offscreen page retention and wheel scrolling before and after a pause.

Run scripts/run_e2e_tests.sh probe_page_scroll. Each local window has a
distinct article. Compare a full screenshot for each window at the same
scroll offset before and after the test. Intervals measure changes in
scrollY sampled by requestAnimationFrame, not hardware presentation time.
"""
from __future__ import annotations

import base64
import contextlib
import hashlib
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, PAGE, now

ARTICLE = """<!doctype html><meta charset="utf-8"><title>Scroll trial</title>
<style>
  html { scrollbar-width: none }
  body { margin: 0; background: #163447; color: white; font: 16px system-ui }
  main { background: linear-gradient(100deg,#123456,#207c88); padding: 12px;
         display: grid; grid-template-columns: repeat(3,1fr); gap: 10px }
  em { font-size: 14px; color: #c7e9fc }
  section { border: 2px solid #a1def2; border-radius: 20px; padding: 16px;
            background: linear-gradient(20deg,#003954,#007994); height: 150px; contain: paint }
  section:nth-child(odd) { background: #28516b }
  p { margin: 0; font: 18px Georgia }
</style><main>ROWS</main>"""


class ArticleServer(Journal):
    def respond(self, host, path):
        code, mime, body, headers = super().respond(host, path)
        if path.startswith("/paper/"):
            index = int(path.split("/")[-1])
            rows = "".join(
                f"<section><em>{i:04d} / 1050</em><h2>Forest trail {index} / {i}</h2>"
                "<p>A place to watch the sunlight reflect on the leaves.</p></section>" for i in range(1050)
            )
            body = body.replace(PAGE, ARTICLE.replace("ROWS", rows).encode())
        return code, mime, body, headers


class PageScroll(Measurements):
    def digest(self, session):
        image = self.m.cdp.call("Page.captureScreenshot", {"format": "png"}, session)
        return hashlib.sha256(base64.b64decode(image["data"])).hexdigest()

    def move(self, stage, session, amount, speed):
        y = self.m.eval("""(() => {
            window.done = false;
            window.framesSeen = [];
            const sample = t => {
                if (done) return;
                framesSeen.push([t, scrollY]);
                requestAnimationFrame(sample);
            };
            requestAnimationFrame(sample);
            return scrollY;
        })()""", session)
        prior = self.sample()
        begin = time.monotonic()
        self.m.cdp.call("Input.synthesizeScrollGesture", {
            "x": 240, "y": 185, "yDistance": -amount, "speed": speed,
            "gestureSourceType": "mouse", "preventFling": True,
        }, session)
        elapsed = (time.monotonic() - begin) * 1000
        pairs = self.m.eval("""new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => {
            window.done = true;
            resolve(framesSeen);
        })))""", session)
        self.resources(f"scroll-cpu-{stage}", prior, self.sample())
        self.assertGreater(len(pairs), 6)
        changes = [p for i, p in enumerate(pairs) if i == 0 or p[1] != pairs[i - 1][1]]
        self.assertGreater(len(changes), 5)
        intervals = [round(b[0] - a[0], 3) for a, b in zip(changes[1:], changes[2:])]
        total = pairs[-1][1] - y
        report(stage=f"scroll-{stage}", time_ms=round(elapsed, 2), frames=len(pairs), steps=len(changes) - 1,
               distance=total, interval=timings(intervals), stalls=sum(d > 30 for d in intervals), max_ms=max(intervals))
        self.assertAlmostEqual(total, amount, delta=8)

    def test_move(self):
        with contextlib.ExitStack() as stack:
            self.server = stack.enter_context(contextlib.closing(ArticleServer()))
            self.m = stack.enter_context(contextlib.closing(Merlin(
                self.server, implicit_start=True, throttle_inactive=True, **self.local_profile)))
            for i in range(4):
                t = now()
                self.ok(self.m.browserctl("open", url=self.server.url(f"/paper/{i}", f"loaded{i}.test"),
                                          where="window" if i else "current"))
                self.server.event(i, "load", t)
                self.server.event(i, "fcp", t)
            pages = sorted((p["url"], p["targetId"]) for p in self.m.cdp.pages() if "/paper/" in p["url"])
            self.assertEqual(len(pages), 4)
            self.assertEqual(len({t["window"] for t in self.m.tabs()}), 4)
            sessions = [self.m.cdp.session_for(key) for _, key in pages]
            position = """(async () => {
                await document.fonts.ready;
                scrollTo(0, 19368);
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                return [scrollY, document.visibilityState, innerWidth, innerHeight, devicePixelRatio];
            })()"""
            sizes = [self.m.eval(position, s) for s in sessions]
            self.assertTrue(all(v[0] == 19368 and v[1] == "visible" for v in sizes), sizes)
            digests = [self.digest(s) for s in sessions]
            self.assertEqual(len(set(digests)), len(pages))
            report(stage="scroll-live", sizes=sizes, digests=digests, **self.memory(1))
            self.move("warm", sessions[-1], 7200, 3850)
            self.move("first", sessions[-1], -7200, 5400)
            # Visit six positions in every window so a return has a warm scrollback buffer.
            for session in sessions:
                for offset in range(22568, 19367, -640):
                    self.m.eval("""(async () => {
                        scrollTo(0, OFFSET);
                        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                    })()""".replace("OFFSET", str(offset)), session)
            report(stage="scroll-stop", **self.memory(1))
            before = self.sample()
            # Sample once after two short trim intervals, then give Chromium's
            # longer timer and the resource pool time to release unused tiles.
            report(stage="scroll-paused", **self.memory(22))
            time.sleep(50)
            self.resources("scroll-idle-cpu", before, self.sample())
            report(stage="scroll-idle", **self.memory(0))
            self.move("resume", sessions[-1], 7600, 5200)
            self.move("return", sessions[-1], -7600, 3800)
            for session, size, digest in zip(sessions, sizes, digests):
                self.assertEqual(self.m.eval(position, session), size)
                self.assertEqual(self.digest(session), digest)
            report(stage="scroll-restored", **self.memory(2))
            self.assertEqual(len(self.server.requests_to("/paper/")), len(sessions))
