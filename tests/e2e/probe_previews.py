"""Measure repeated tab previews and check that transient page updates appear.

Run scripts/run_e2e_tests.sh probe_previews. This records Chrome's preview
readbacks and worker time, then verifies a new background colour on the
actual thumbnail returned to the native tab switcher.
"""

from __future__ import annotations
import base64
import contextlib
import json
import time

from merlin_e2e import Merlin, wait_until
from probe_efficiency import report
from probe_runtime import Journal, Measurements, now


class Previews(Measurements):
    def preview(self, key):
        def read():
            reply = self.m.shell_call("tabs.thumbnail", {"tabId": key})
            self.ok(reply)
            return reply.get("result")

        image = wait_until(read, message="tab preview")
        self.assertTrue(image.startswith("data:image/jpeg;base64,"))
        jpeg = base64.b64decode(image.split(",", 1)[1], validate=True)
        self.assertTrue(jpeg.startswith(b'\xff\xd8') and jpeg.endswith(b'\xff\xd9'))
        return jpeg

    def turn(self, i):
        start = now()
        self.ok(self.m.browserctl("focus", tab=i + 1))
        self.server.event(i, "vis", start)

    def test_previews(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Journal()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(self.server, throttle_inactive=True)))
            for i in range(4):
                self.load(i, i > 0)
                time.sleep(.25)
            time.sleep(2)
            for i in range(4):
                self.turn(i)
                time.sleep(.25)

            ids = [row['id'] for row in self.m.snapshot()['tabs']]
            old = [self.preview(key) for key in ids]
            report(stage="preview-bytes", sizes=[len(v) for v in old])
            cdp = self.m.cdp
            cdp.events.clear()
            cdp.call("Tracing.start", {"categories": "-*,ui,latency", "transferMode": "ReportEvents"})
            try:
                time.sleep(.2)
                before = self.sample()
                for turn in range(32):
                    self.turn(turn % 4)
                    time.sleep(.17)
                time.sleep(.28)
                self.resources("preview-resources", before, self.sample())
            finally:
                cdp.call("Tracing.end")

            def collected():
                cdp.call("Browser.getVersion")
                return next((e for e in cdp.events if e["method"] == "Tracing.tracingComplete"), None)

            done = wait_until(collected, message="preview trace")
            self.assertFalse(done["params"].get("dataLossOccurred"))
            events = [p for e in cdp.events if e["method"] == "Tracing.dataCollected" for p in e["params"]["value"]]
            samples = [p for p in events if p["name"] == "Tab.Preview.CompressJPEG" and p["ph"] in ("B", "X")]
            comparisons = [p for p in events if p["name"] == "Merlin.CompareTabPreview"]
            report(stage="previews", compare_ms=round(sum(p.get("dur", 0) for p in comparisons)/1000, 3),
                   copies=sum(p["name"] == "Tab.Preview.RequestReadback" for p in events),
                   encodes=len(samples), encode_ms=round(sum(p.get("dur", 0) for p in samples)/1000, 3),
                   reused=sum(p["name"] == "Merlin.ReuseTabJPEG" for p in events),
                   same=sum(self.preview(key) == jpeg for key, jpeg in zip(ids, old)), **self.memory(0))
            self.turn(0)
            self.m.eval("""(async () => {
                document.body.style.background = '#950123';
                await new Promise(requestAnimationFrame);
                await new Promise(requestAnimationFrame);
                return true;
            })()""")
            time.sleep(.22)
            self.turn(1)
            wait_until(lambda: self.preview(ids[0]) != old[0], message="updated tab preview")
            current = self.preview(ids[0])
            data = "data:image/jpeg;base64," + base64.b64encode(current).decode('ascii')
            decoded = self.m.eval("""(async () => {
                const image = new Image();
                image.src = URL;
                await image.decode();
                const c = document.createElement('canvas').getContext('2d');
                c.drawImage(image, 0, 0);
                return {width: image.naturalWidth, height: image.naturalHeight,
                        rgba: Array.from(c.getImageData(4, 4, 1, 1).data)};
            })()""".replace("URL", json.dumps(data)))
            report(stage="preview-image", width=decoded["width"], height=decoded["height"],
                   bytes=len(current))
            colours = decoded["rgba"]
            # The page's new background is dark red. JPEG is lossy.
            self.assertEqual(len(colours), 4)
            for actual, expected in zip(colours, (149, 1, 35, 255)):
                self.assertAlmostEqual(actual, expected, delta=14)
            self.assertEqual(len(self.server.requests_to('/paper/')), 4)
