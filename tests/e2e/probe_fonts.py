"""Measure local text shaping on separate sites, then check the rendered text.

The fixture exercises system fallback, bidirectional runs, ligatures, emoji,
variable fonts and a web font with known metrics. Compare the PNG and layout
digests only on the same display, OS and font set. The screenshot and canvas
checks run after the footprint readings.
"""
from __future__ import annotations

import base64
import contextlib
import hashlib
import json
import os
from pathlib import Path
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, PAGE, now


FONT_PAGE = """<!doctype html><meta charset="utf-8"><title>Letter samples</title>
<style>
@font-face { font-family: Square; src: url(/square.woff2); }
@font-face { font-family: Book; src: url(/variable.ttf); font-weight: 100 900; }
body { background: white; color: black; margin: 20px; font: 22px/1.6 system-ui; }
p { margin: 0; white-space: pre; }
b { font-weight: 700; }
</style>
<p>affinity · office · façade · fi fl ff ffi · A&#x30A; · <b>WAVE AVATAR</b></p>
<p style="font: italic 27px Georgia">First light over the harbour</p>
<p lang="ja">日本語の文章と漢字、ひらがな、カタカナ</p>
<p lang="zh-Hans">日落时的城市，标点和数字 123 ︙</p>
<p lang="ko">한글 자모와 문장 부호 · 서울 시각</p>
<p lang="ar"><bdi>العَرَبِيَّةُ في الصَّباح</bdi> · 12:45</p>
<p lang="he"><bdi>שָׁלוֹם עוֹלָם</bdi> · ABC 034</p>
<p lang="hi">सुबह की रोशनी में शहर की सड़कें</p>
<p>🌅 🙂 🤝🏽 👩🏽‍🚀 🏳️‍🌈 &#x2764;&#xFE0E; &#x2764;&#xFE0F;</p>
<p style="font: 28px Book">Book AVATAR · <b>different weights</b></p>
<p style="font: 20px Square">AHEM</p>
""".encode()


class Fonts(Journal):
    def __init__(self):
        root = Path(os.environ.get("CHROMIUM_SRC", "~/chromium/src")).expanduser()
        root /= "third_party/blink/web_tests"
        self.fonts = {
            "/square.woff2": ("font/woff2", (root / "resources/Ahem.woff2").read_bytes()),
            "/variable.ttf": ("font/ttf", (root / "third_party/Amstelvar/Amstelvar.ttf").read_bytes()),
        }
        super().__init__()

    def respond(self, host, path):
        if path in self.fonts:
            kind, body = self.fonts[path]
            return 200, kind, body, {"Cache-Control": "max-age=3600"}
        status, kind, body, headers = super().respond(host, path)
        if path.startswith("/paper/"):
            body = FONT_PAGE + body.removeprefix(PAGE)
        return status, kind, body, headers


LAYOUT = """(async () => {
    await document.fonts.ready;
    const ctx = document.createElement('canvas').getContext('2d');
    const widths = Array.from(document.querySelectorAll('p'), p => {
        const span = document.createRange();
        span.selectNodeContents(p);
        const style = getComputedStyle(p);
        ctx.font = style.font;
        const run = ctx.measureText(p.textContent);
        return [span.getBoundingClientRect().width, run.width,
                run.actualBoundingBoxAscent, run.actualBoundingBoxDescent];
    });
    return [Array.from(document.fonts, font => font.status), widths];
})()"""


class FontTables(Measurements):
    def fingerprint(self):
        status, widths = self.m.eval(LAYOUT)
        self.assertEqual(status, ["loaded", "loaded"])
        self.assertEqual(len(widths), 11)
        self.assertTrue(all(w[0] > 0 and w[1] > 0 for w in widths))
        self.assertEqual(widths[-1][:2], [80, 80])
        picture = self.m.cdp.call("Page.captureScreenshot", {
            "format": "png", "clip": {"x": 0, "y": 0, "width": 720, "height": 450, "scale": 1},
        }, self.m.active_session())
        png = base64.b64decode(picture["data"], validate=True)
        self.assertTrue(png.startswith(b"\x89PNG\r\n\x1a\n"))
        self.assertGreater(len(png), 10000)
        return (hashlib.sha256(json.dumps(widths).encode()).hexdigest(),
                hashlib.sha256(png).hexdigest())

    def test_tables(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Fonts()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(
                self.server, preferences=self.fixed_lists, throttle_inactive=True)))
            time.sleep(2)
            load, paint = [], []
            count = 10
            for i in range(count):
                loaded, painted = self.load(i, i > 0)
                load.append(loaded)
                paint.append(painted)
                time.sleep(.15)
            report(stage="fonts-live", n=count, load=timings(load), paint=timings(paint),
                   **self.memory(3))
            report(stage="fonts-idle", n=count, **self.memory(15))
            before = self.fingerprint()
            revisit = []
            for i in range(count):
                begin = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                revisit.append(self.server.event(i, "vis", begin))
                time.sleep(.1)
            self.assertEqual(before, self.fingerprint())
            self.assertEqual(len(self.server.requests_to("/paper/")), count)
            report(stage="fonts-revisit", switch=timings(revisit), layout=before[0], png=before[1])
