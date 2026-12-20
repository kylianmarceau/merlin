"""Measure eight separate image grids while scrolling and revisiting tabs.

Run with scripts/run_e2e_tests.sh probe_gallery. Each origin serves 24
different lossless images at double the CSS resolution. The generated images
compress well but still exercise decoding, tile memory and GPU resources.
No external assets, cache priming, simulated memory pressure or forced GC.
"""
from __future__ import annotations

import contextlib
import struct
import time
import zlib

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


def picture(index):
    """Make a 704 by 396 RGB PNG with a known top-left pixel."""
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    width, height = 704, 396
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width // 32):
            rows.extend(bytes([(index * 9 + x * 7) % 256, (y + index) % 256, 150 + (x * 3 + y) % 100]) * 32)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 2)) + chunk(b"IEND", b"")


PAGE = b"""<!doctype html><meta charset="utf-8"><title>Collection</title>
<style>
body { margin: 0; font: 16px system-ui; }
h1 { margin: 15px; }
main { display: grid; grid-template-columns: repeat(3, 352px); gap: 8px; }
figure { margin: 0; }
img { display: block; width: 352px; height: 198px; }
</style>
<h1>Collection</h1>
<main></main>
<script>
const page = Number(location.pathname.split('/').pop());
const grid = document.querySelector("main");
for (let i = 0; i < 24; ++i) {
    const figure = document.createElement('figure');
    const caption = document.createElement('figcaption');
    const photo = document.createElement('img');
    photo.src = '/picture/' + i;
    caption.textContent = 'Study ' + (i + 1);
    figure.append(photo, caption);
    grid.appendChild(figure);
}
const frame = () => new Promise(requestAnimationFrame);
function eventTime(kind, when = performance.now()) {
    fetch('/evt/' + page + '/' + kind + '/' + (performance.timeOrigin + when), {cache:'no-store'});
}
new PerformanceObserver(list => {
    for (const e of list.getEntries()) if (e.name === 'first-contentful-paint') eventTime('fcp', e.startTime);
}).observe({type:'paint',buffered:true});
addEventListener('load', async () => {
    eventTime('load');
    await frame();
    await frame();
    eventTime('render');
});
document.addEventListener('visibilitychange', async () => {
    if (document.hidden) return;
    await frame();
    await frame();
    eventTime('visible');
});
async function scrollGrid() {
    const stamps = [await frame()];
    const distance = document.documentElement.scrollHeight - innerHeight;
    for (let i = 1; i <= 80; ++i) {
        scrollTo(0, distance * (1 - Math.abs(i / 40 - 1)));
        stamps.push(await frame());
    }
    return stamps.slice(1).map((t, i) => t - stamps[i]);
}
async function checkImages() {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    const ctx = canvas.getContext("2d", {willReadFrequently:true});
    for (const [i, image] of Array.from(document.images).entries()) {
        await image.decode();
        if (image.naturalWidth !== 704 || image.naturalHeight !== 396) return false;
        ctx.drawImage(image, 0, 0);
        const [r,g,b,a] = ctx.getImageData(0,0,1,1).data;
        if (r !== i * 9 || g !== i || b !== 150 || a !== 255) return false;
    }
    return document.images.length === 24 && scrollY === 0;
}
</script>"""


class Album(Journal):
    def __init__(self):
        self.photos = [picture(i) for i in range(24)]
        super().__init__()

    def respond(self, host, path):
        if path.startswith("/album/"):
            return 200, "text/html", PAGE, {"Cache-Control": "no-store"}
        if path.startswith("/picture/"):
            return 200, "image/png", self.photos[int(path.split("/")[-1])], {"Cache-Control": "max-age=3600"}
        return super().respond(host, path)


class Gallery(Measurements):
    def test_gallery(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Album()))
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, preferences=self.fixed_lists,
                       throttle_inactive=True, shell_preferences={"showBookmarks": "off"})))
            time.sleep(2)
            n = 8
            fcp, loads, switches = [], [], []
            for i in range(n):
                url = self.server.url(f"/album/{i}", f"album{i}.test")
                begin = now()
                if i:
                    self.ok(self.m.shell_call("tabs.create", {"url": url}))
                else:
                    self.ok(self.m.browserctl("open", url=url, where="current"))
                loads.append(self.server.event(i, "load", begin))
                fcp.append(self.server.event(i, "fcp", begin))
                self.server.event(i, "render", begin)
                time.sleep(.25)
            report(stage="gallery", n=n, load=timings(loads), fcp=timings(fcp), **self.memory(3))
            report(stage="gallery-settled", n=n, **self.memory(33))
            frames = [round(dt, 2) for dt in self.m.eval("scrollGrid()")]
            self.assertEqual(len(frames), 80)
            report(stage="gallery-scroll", frame=timings(frames), over25=sum(t > 25 for t in frames),
                   samples=frames, **self.memory(2))
            for i in range(n):
                begin = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                switches.append(self.server.event(i, "visible", begin))
                time.sleep(.25)
            report(stage="gallery-revisit", switch=timings(switches), samples=switches, **self.memory(2))
            # Read back pixels after taking the last measurements. Reading all
            # 192 pictures during the test would itself force extra decodes.
            for i in range(n):
                begin = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                self.server.event(i, "visible", begin)
                self.assertTrue(self.m.eval("checkImages()"))
            self.assertEqual(len(self.server.requests_to("/album/")), n)
            self.assertEqual(len(self.server.requests_to("/picture/")), 24 * n)
