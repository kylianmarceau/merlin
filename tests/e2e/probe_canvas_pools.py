"""Exercise compositor image pools while a page pauses and resumes drawing.

Four 1280x720 canvases change color, pause in the foreground
and resume twice. Keep both the displayed frame (whole screenshot) and the
drawing contents (a known pixel per canvas) intact across idle periods.
WebGL alternates versions and explicitly preserves the first canvas.
"""
from __future__ import annotations

import base64
import contextlib
import hashlib
import time

from merlin_e2e import Merlin, PageServer
from probe_efficiency import report, timings
from probe_runtime import Measurements


DOCUMENT = r"""<!doctype html><meta charset="utf-8"><title>Canvas graphs</title>
<style>body{margin:0;display:grid;grid-template-columns:repeat(2,450px)}canvas{width:450px;height:300px}</style>
<body><script>
const nextFrame = () => new Promise(requestAnimationFrame);
const contexts = [], errors = [];
let sample = 0, device, format, bgra, webgl;
function color(i) { return [(sample * 3 + i * 23) % 256, 64 + i * 32, 127, 255]; }
function verify(i, pixel) {
    if (pixel.length !== 4 || color(i).some((c, j) => Math.abs(c - pixel[j]) > 1))
        errors.push([sample, i, ...pixel]);
}
async function setup(mode) {
    webgl = mode === "webgl";
    if (mode === "webgpu") {
        const adapter = await navigator.gpu?.requestAdapter();
        if (!adapter) return "no adapter";
        device = await adapter.requestDevice();
        device.addEventListener("uncapturederror", event => errors.push(event.error.message));
        device.lost.then(info => errors.push(info.message));
        format = navigator.gpu.getPreferredCanvasFormat();
        bgra = format.startsWith("bgra");
    }
    for (let i = 0; i < 4; ++i) {
        const canvas = document.createElement('canvas');
        document.body.appendChild(canvas);
        canvas.width = 1280;
        canvas.height = 720;
        canvas.addEventListener("contextlost", () => errors.push("lost context"));
        // Do not let the verification reads switch the original surface to software.
        const ctx = webgl
            ? canvas.getContext(i % 2 ? "webgl2" : "webgl", {preserveDrawingBuffer: i === 0})
            : canvas.getContext(mode, {willReadFrequently: false});
        if (!ctx) return "no context";
        if (webgl) {
            canvas.addEventListener("webglcontextlost", () => errors.push("lost WebGL context"));
            const attrs = ctx.getContextAttributes();
            if (!attrs.antialias || !attrs.depth || attrs.preserveDrawingBuffer !== (i === 0))
                return "missing WebGL attachments";
        }
        if (device) {
            ctx.configure({device, format, alphaMode: "opaque",
                usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC});
        }
        contexts.push(ctx);
    }
    return "ready";
}
function draw2d(ctx, i) {
    const [r, g, b] = color(i);
    ctx.fillStyle = 'rgb(' + r + ',' + g + ',' + b + ')';
    ctx.fillRect(0, 0, 1280, 720);
    ctx.fillStyle = "#C7E4FF";
    for (let j = 0; j < 80; ++j) {
        const height = 50 + (j * 33 + sample * 4 + i * 70) % 500;
        ctx.fillRect(j * 16, 720 - height, 14, height);
    }
}
async function drawGPU(readback) {
    const encoder = device.createCommandEncoder();
    const buffer = readback ? device.createBuffer({size: 1024, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST}) : null;
    contexts.forEach((ctx, i) => {
        const texture = ctx.getCurrentTexture();
        const pass = encoder.beginRenderPass({colorAttachments: [
            {view: texture.createView(), loadOp: "clear", clearValue: color(i).map(c => c/255), storeOp: "store"}
        ]});
        pass.end();
        if (readback)
            encoder.copyTextureToBuffer({texture}, {buffer, offset: i*256, bytesPerRow: 256}, [1, 1, 1]);
    });
    device.queue.submit([encoder.finish()]);
    if (readback) {
        await buffer.mapAsync(GPUMapMode.READ);
        const bytes = new Uint8Array(buffer.getMappedRange());
        contexts.forEach((ctx, i) => {
            const pixel = Array.from(bytes.subarray(i*256, i*256+4));
            if (bgra) [pixel[0], pixel[2]] = [pixel[2], pixel[0]];
            verify(i, pixel);
        });
        buffer.unmap();
        buffer.destroy();
    }
}
function verify2d() {
    contexts.forEach((ctx, i) => verify(i, ctx.getImageData(0, 0, 1, 1).data));
}
function drawGL(gl, i) {
    const [r, g, b] = color(i);
    gl.clearColor(r / 255, g / 255, b / 255, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
}
function verifyGL(gl, i) {
    const data = new Uint8Array(4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, data);
    verify(i, data);
    if (gl.isContextLost() || gl.getError() !== gl.NO_ERROR) errors.push(["GL error", i]);
}
async function animate(steps) {
    if (sample && webgl) verifyGL(contexts[0], 0);
    else if (sample && !device) verify2d();
    const start = performance.now(), frames = [];
    for (let i = 0; i < steps; i++) {
        await nextFrame();
        frames.push(performance.now());
        sample++;
        if (device) await drawGPU(i + 1 === steps);
        else if (webgl) contexts.forEach(drawGL);
        else contexts.forEach(draw2d);
    }
    if (webgl) contexts.forEach(verifyGL);
    else if (!device) verify2d();
    await nextFrame();
    await nextFrame();
    return {start: frames[1] - start, frames, errors, sample,
            sizes: contexts.map(ctx => [ctx.canvas.width, ctx.canvas.height])};
}
</script>""".encode()


class Charts(PageServer):
    def respond(self, host, path):
        if path == "/charts":
            return 200, "text/html", DOCUMENT, {"Cache-Control": "no-store"}
        return super().respond(host, path)


class CanvasPools(Measurements):
    def screenshot(self):
        picture = self.m.cdp.call("Page.captureScreenshot", {
            "format": "png", "clip": {"x": 0, "y": 0, "width": 900, "height": 600, "scale": 1}
        }, self.m.active_session())
        return hashlib.sha256(base64.b64decode(picture["data"], validate=True)).hexdigest()

    def test_graphs(self):
        self.measure_graphs("2d")

    def test_webgpu(self):
        self.measure_graphs("webgpu")

    def test_webgl(self):
        self.measure_graphs("webgl")

    def measure_graphs(self, mode):
        with contextlib.ExitStack() as stack:
            self.server = stack.enter_context(contextlib.closing(Charts()))
            self.m = stack.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, throttle_inactive=True)))
            self.m.open("/charts")
            self.assertTrue(self.m.eval("innerWidth >= 900 && innerHeight >= 600 && !document.hidden"))
            state = self.m.eval(f"setup('{mode}')")
            if state == "no adapter" and mode == "webgpu":
                self.skipTest("WebGPU adapter unavailable")
            self.assertEqual(state, "ready")
            time.sleep(2)
            for cycle in range(3):
                before = self.sample()
                data = self.m.eval("animate(118)")
                self.resources(f"canvas-{mode}-draw-{cycle}", before, self.sample())
                self.assertEqual(data["errors"], [])
                self.assertEqual(data["sizes"], [[1280, 720]] * 4)
                frames = data["frames"]
                gaps = [y - x for x, y in zip(frames, frames[1:])]
                self.assertEqual(len(frames), 118)
                tag = f"canvas-{mode}-{cycle}"
                report(stage=tag + "-interval", interval=timings(gaps), late=sum(gap > 25 for gap in gaps),
                       resume=data["start"], pixels=data["sizes"])
                begin = time.monotonic()
                report(stage=tag + "-active", **self.memory(0))
                original = self.screenshot()
                time.sleep(max(0, 11 + begin - time.monotonic()))
                report(stage=tag + "-rest", **self.memory(0))
                self.assertEqual(self.screenshot(), original)
                self.assertEqual(self.m.eval("errors"), [])
                self.assertEqual(self.m.eval("sample"), (cycle + 1) * 118)
