"""Check canvas and video snapshots handed out before and after idle cleanup.

A dedicated worker keeps a transferred image alive across a pause longer
than two image-pool cleanup intervals. The worker draws new frames before
checking both the old image and the most recent one. Closing a worker
with returned images also exercises cancellation of pending cleanup.
"""
from __future__ import annotations

import contextlib
import json
import time

from merlin_e2e import Merlin, PageServer
from probe_runtime import Measurements


SCRIPT = r"""
const output = new OffscreenCanvas(2, 2).getContext("2d", {willReadFrequently: true});
const canvas = new OffscreenCanvas(640, 360);
let ctx, device, held, mode;
const errors = [];
canvas.addEventListener("contextlost", () => errors.push("lost context"));
canvas.addEventListener("webglcontextlost", () => errors.push("lost WebGL context"));

async function configure() {
    if (mode === "webgpu") {
        const adapter = await navigator.gpu?.requestAdapter();
        if (!adapter) return "no adapter";
        device = await adapter.requestDevice();
        device.addEventListener("uncapturederror", event => errors.push(event.error.message));
        device.lost.then(info => errors.push(info.message));
    }
    ctx = canvas.getContext(mode === "video" ? "2d" : mode,
                            {antialias: false, willReadFrequently: false});
    if (!ctx) throw Error("missing canvas context");
    if (device) ctx.configure({device, format: navigator.gpu.getPreferredCanvasFormat()});
    return "ready";
}
function expected(i) { return [30 + i * 7, 200 - i * 5, 64, 255]; }
function check(image, i) {
    output.drawImage(image, 0, 0);
    const actual = output.getImageData(0, 0, 1, 1).data;
    if (expected(i).some((c, j) => Math.abs(c - actual[j]) > 2))
        errors.push({index: i, actual: [...actual]});
}
async function draw(i) {
    const color = expected(i);
    if (device) {
        const encoder = device.createCommandEncoder();
        const pass = encoder.beginRenderPass({colorAttachments: [
            {view: ctx.getCurrentTexture().createView(), loadOp: "clear", storeOp: "store",
             clearValue: color.map(c => c/255)}
        ]});
        pass.end();
        device.queue.submit([encoder.finish()]);
    } else if (mode.startsWith("webgl")) {
        ctx.clearColor(...color.map(c => c/255));
        ctx.clear(ctx.COLOR_BUFFER_BIT);
        if (ctx.isContextLost() || ctx.getError()) throw Error("WebGL error");
    } else {
        const [r, g, b] = color;
        ctx.fillStyle = 'rgb(' + r + ',' + g + ',' + b + ')';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        if (mode === "video") {
            const frame = new VideoFrame(canvas, {timestamp: i * 1000});
            try {
                return await createImageBitmap(frame);
            } finally {
                frame.close();
            }
        }
    }
    return canvas.transferToImageBitmap();
}
onmessage = async event => {
    try {
        const {stage, kind} = event.data;
        if (stage === "begin") {
            mode = kind;
            const configured = await configure();
            if (configured !== "ready") return postMessage(configured);
        }
        const offset = stage === "begin" ? 0 : 12;
        for (let i = offset; i < offset + 12; i++) {
            const image = await draw(i);
            check(image, i);
            if (i === 0) held = image;
            else image.close();
        }
        if (stage === "resume") {
            check(held, 0);
            held.close();
        }
        if (device) await device.queue.onSubmittedWorkDone();
        postMessage({stage, errors});
    } catch (error) {
        postMessage({error: String(error)});
    }
};
"""

START = r"""
const script = new Blob([SOURCE_TEXT], {type: "text/javascript"});
const url = URL.createObjectURL(script), workers = new Map();
for (const kind of ["2d", "webgl", "webgl2", "webgpu", "video"]) {
    workers.set(kind, new Worker(url));
}
URL.revokeObjectURL(url);
async function run(stage) {
    return Object.fromEntries(await Promise.all(Array.from(workers, ([kind, w]) =>
        new Promise((resolve, reject) => {
            w.onerror = event => reject(Error(kind + ": " + event.message));
            w.onmessage = event => {
                if (event.data === "no adapter") {
                    workers.delete(kind);
                    w.terminate();
                }
                resolve([kind, event.data]);
            };
            w.postMessage({kind, stage});
        }))));
}
run("begin")
"""


class Offscreen(Measurements):
    def test_idle_ownership(self):
        with contextlib.ExitStack() as stack:
            self.server = stack.enter_context(contextlib.closing(PageServer()))
            self.m = stack.enter_context(contextlib.closing(
                Merlin(self.server, **self.local_profile, throttle_inactive=True)))
            self.m.open("/doc")
            kinds = {"2d", "webgl", "webgl2", "video", "webgpu"}
            for stage in ("begin", "resume"):
                script = START.replace("SOURCE_TEXT", json.dumps(SCRIPT)) if stage == "begin" else 'run("resume")'
                states = self.m.eval(script)
                self.assertEqual(set(states), kinds)
                for kind, state in states.items():
                    if stage == "begin" and kind == "webgpu" and state == "no adapter":
                        kinds.remove(kind)
                        print("WebGPU adapter unavailable, checking other contexts")
                        continue
                    self.assertEqual(state, {"stage": stage, "errors": []}, kind)
                if stage == "begin":
                    time.sleep(11)
            self.assertTrue(self.m.eval("workers.forEach(w => w.terminate()); true"))
            time.sleep(6)
            self.assertEqual(self.m.eval("document.readyState"), "complete")
