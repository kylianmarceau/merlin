"""Time rapid rotations and check that all eight pages recover their original pixels.

Run scripts/run_e2e_tests.sh probe_tab_switching on each isolated build.
Waits start after the destination has received its second animation frame.
"""
import base64
import contextlib
import hashlib
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


class RotationServer(Journal):
    def respond(self, host, path):
        code, mime, body, headers = super().respond(host, path)
        if path.startswith("/paper/"):
            index = int(path.split("/")[-1])
            body = body.replace(b"<h1>Field notes</h1>", (
                f"<style>body {{background:hsl({index * 45}deg 55% 78%)}}</style>"
                f"<h1>Field notes {index}</h1>"
            ).encode())
        return code, mime, body, headers


class Switching(Measurements):
    def digest(self, index):
        cdp = self.m.cdp
        url = self.server.url(f"/paper/{index}", f"loaded{index}.test")
        self.assertEqual(self.m.active_tab()["url"], url)
        target, = [page["targetId"] for page in cdp.pages() if page["url"] == url]
        shot = cdp.call("Page.captureScreenshot", {"format": "png"}, cdp.session_for(target))
        return hashlib.sha256(base64.b64decode(shot["data"])).digest()

    def focus(self, index):
        start = now()
        self.ok(self.m.browserctl("focus", tab=index + 1))
        return self.server.event(index, "vis", start)

    def test_rotations(self):
        with contextlib.ExitStack() as stack:
            self.server = stack.enter_context(contextlib.closing(RotationServer()))
            self.m = stack.enter_context(contextlib.closing(
                Merlin(self.server, implicit_start=True, throttle_inactive=True, **self.local_profile)))
            pixels = []
            for i in range(8):
                self.load(i, i > 0)
                time.sleep(.15)
                pixels.append(self.digest(i))
            self.assertEqual(len(set(pixels)), 8)
            report(stage="rotation-start", **self.memory(2))

            delays_ms = (35, 100, 245, 600)
            block = 20
            visible = []
            with self.presentation_trace(block * len(delays_ms)) as readings:
                before = self.sample()
                for delay in delays_ms:
                    for _ in range(block):
                        visible.append(self.focus(len(visible) % 6))
                        time.sleep(delay / 1000)
                after = self.sample()
            self.resources("rotation-cost", before, after)
            for i, delay in enumerate(delays_ms):
                span = slice(i * block, (i + 1) * block)
                report(stage=f"rotation-wait-{delay}", visible=timings(visible[span]),
                       **self.presentation_metrics(readings[span]))
            report(stage="rotation-all", visible=timings(visible),
                   **self.presentation_metrics(readings), **self.memory(2))
            # Keep all screenshot requests outside the latency and CPU sample.
            for i, original in enumerate(pixels):
                self.focus(i)
                self.assertEqual(self.digest(i), original, f"page {i} changed after rotation")
            self.assertEqual(len(self.server.requests_to("/paper/")), len(pixels))
