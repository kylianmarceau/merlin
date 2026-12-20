"""Memory after macOS releases overlay images and time to the next paint.

Run scripts/run_e2e_tests.sh probe_overlays. The test shell keeps windows
drawable, even though the app is launched in the background. The active
window in the single-page test also paints a new colour after the idle
interval. Check the actual pixels in the compositor's screenshot.
"""
from __future__ import annotations

import json

from probe_efficiency import report, timings
from probe_runtime import Measurements, now


class Overlays(Measurements):
    def check_colour(self, session, expected):
        shot = self.m.cdp.call("Page.captureScreenshot", {
            "format": "png", "clip": {"x": 0, "y": 0, "width": 24, "height": 24, "scale": 1},
        }, session)
        pixels = self.m.eval("""(async () => {
            const image = new Image();
            image.src = URL;
            await image.decode();
            const ctx = document.createElement('canvas').getContext('2d');
            ctx.drawImage(image, 0, 0);
            return Array.from(ctx.getImageData(6, 6, 1, 1).data);
        })()""".replace("URL", json.dumps("data:image/png;base64," + shot["data"])), session)
        self.assertEqual(len(pixels), 4)
        for value, channel in zip(pixels, [*expected, 255]):
            self.assertAlmostEqual(value, channel, delta=8)

    def test_idle_page(self):
        with self.launch():
            self.load(0, False)
            report(stage="overlay-live", **self.memory(2))
            report(stage="overlay-idle", **self.memory(12))
            # Time through two animation frames as in the visibility probe.
            # Then animate for one second on a 60 Hz display.
            resume, intervals = self.m.eval("""(async () => {
                const start = performance.now();
                document.body.style.backgroundColor = '#950123';
                await new Promise(requestAnimationFrame);
                await new Promise(requestAnimationFrame);
                const resume = performance.now() - start;
                const frames = [];
                for (let i = 0; i < 60; ++i) {
                    document.body.style.backgroundColor = i % 2 ? '#950123' : '#813383';
                    frames.push(await new Promise(requestAnimationFrame));
                }
                return [resume, frames.slice(1).map((v, i) => v - frames[i])];
            })()""")
            report(stage="overlay-resume", resume=round(resume, 2), interval=timings(intervals))
            self.assertEqual(len(intervals), 59)
            self.check_colour(self.m.active_session(), [149, 1, 35])
            self.assertEqual(len(self.server.requests_to("/paper/")), 1)

    def test_five_windows(self):
        with self.launch():
            self.load(0, False)
            paints = []
            for i in range(1, 5):
                start = now()
                url = self.server.url(f"/paper/{i}", f"loaded{i}.test")
                self.ok(self.m.browserctl("open", url=url, where="window"))
                paints.append(self.server.event(i, "fcp", start))
            self.assertEqual(len({t["window"] for t in self.m.tabs()}), 5)
            report(stage="overlay-windows-live", fcp=timings(paints), **self.memory(2))
            report(stage="overlay-windows-idle", **self.memory(14))
            self.check_windows()
            self.assertEqual(len(self.server.requests_to("/paper/")), 5)

    def check_windows(self):
        # Repaint every window after the idle sample. Each must still
        # show its own document, even after the GPU recycles buffers.
        pages = {p["url"]: p["targetId"] for p in self.m.cdp.pages()}
        windows = []
        for i in range(5):
            url = self.server.url(f"/paper/{i}", f"loaded{i}.test")
            session = self.m.cdp.session_for(pages[url])
            colour = [32 + i * 41, 195 - i * 37, 96]
            self.m.eval("""(async () => {
                document.body.style.backgroundColor = 'rgb(RGB)';
                await new Promise(requestAnimationFrame);
                await new Promise(requestAnimationFrame);
            })()""".replace("RGB", ",".join(map(str, colour))), session)
            windows.append((session, colour))
        for session, colour in windows:
            self.check_colour(session, colour)
