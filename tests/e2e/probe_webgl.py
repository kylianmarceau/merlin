"""Measure WebGL buffers in inactive tabs and check pixels on return.

Each independent origin draws to a 1280 by 720 canvas. Time from selecting
the tab to the animation frame after the next draw. Pixel readback runs
outside that timing. Preserve the framebuffer explicitly on one site and
check it before touching it again. Keep GPU and total footprint separate.
"""
from __future__ import annotations

import contextlib
import json
import time

from merlin_e2e import Merlin
from probe_efficiency import report, timings
from probe_runtime import Journal, Measurements, now


PAGE = b"""<!doctype html><meta charset="utf-8"><title>WebGL</title>
<style>body{margin:0}canvas{width:640px;height:360px;display:block}</style>
<canvas width="1280" height="720"></canvas>
<script>
const page = Number(location.pathname.split('/').pop());
const canvas = document.querySelector("canvas");
const version = 1 + page % 2;
const keep = page === 0;
const gl = canvas.getContext(version === 2 ? "webgl2" : "webgl", {
    antialias: page < 6, depth: true, stencil: true, preserveDrawingBuffer: keep
});
const failures = [];
let draws = 0, returns = 0, verifyResume = false;
canvas.addEventListener("webglcontextlost", () => failures.push("context lost"));
function check(ok, label) { if (!ok) failures.push(label); }
function config() {
    const fields = [gl.RED_BITS,gl.GREEN_BITS,gl.BLUE_BITS,gl.ALPHA_BITS,
                    gl.DEPTH_BITS,gl.STENCIL_BITS,gl.SAMPLE_BUFFERS,gl.SAMPLES,
                    gl.IMPLEMENTATION_COLOR_READ_FORMAT,gl.IMPLEMENTATION_COLOR_READ_TYPE];
    // Alternate the first query. Restoring one attachment must not mask
    // a failure to restore it for a different entry point.
    const first = [() => gl.checkFramebufferStatus(gl.FRAMEBUFFER),
                   () => gl.getParameter(gl.DEPTH_BITS),
                   () => gl.getParameter(gl.IMPLEMENTATION_COLOR_READ_FORMAT)];
    return [first[page % 3](),gl.checkFramebufferStatus(gl.FRAMEBUFFER),
            ...fields.map(f => gl.getParameter(f)),gl.getError()];
}
const original = config();
check(original[1] === gl.FRAMEBUFFER_COMPLETE && original.at(-1) === gl.NO_ERROR,"initial buffer");
function checkBindings() {
    const user = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER,user);
    check(gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_INCOMPLETE_MISSING_ATTACHMENT,
          "empty application framebuffer");
    if (version === 2) {
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER,null);
        check(gl.getParameter(gl.IMPLEMENTATION_COLOR_READ_FORMAT) === original.at(-3),"default read format");
        check(gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING) === user,"application draw binding");
        gl.bindFramebuffer(gl.READ_FRAMEBUFFER,user);
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,null);
        check(gl.getParameter(gl.DEPTH_BITS) === original[6],"default draw depth");
        check(gl.getParameter(gl.READ_FRAMEBUFFER_BINDING) === user,"application read binding");
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);
    gl.deleteFramebuffer(user);
    check(gl.getError() === gl.NO_ERROR,"binding error");
}
function send(kind) {
    fetch('/evt/' + page + '/' + kind + '/' + (performance.timeOrigin + performance.now()), {cache:'no-store'});
}
const program = gl.createProgram();
function shader(kind, text) {
    const s = gl.createShader(kind);
    gl.shaderSource(s,text);
    gl.compileShader(s);
    check(gl.getShaderParameter(s,gl.COMPILE_STATUS),gl.getShaderInfoLog(s));
    gl.attachShader(program,s);
}
if (version === 2) {
    shader(gl.VERTEX_SHADER, '#version 300 es\\nin vec2 p; void main(){gl_Position = vec4(p,0.,1.);}');
    shader(gl.FRAGMENT_SHADER, '#version 300 es\\nprecision mediump float; out vec4 color; void main(){color=vec4(0.,1.,0.,1.);}');
} else {
    shader(gl.VERTEX_SHADER, 'attribute vec2 p; void main(){gl_Position = vec4(p,0.,1.);}');
    shader(gl.FRAGMENT_SHADER, 'precision mediump float; void main(){gl_FragColor = vec4(0.,1.,0.,1.);}');
}
gl.linkProgram(program);
check(gl.getProgramParameter(program,gl.LINK_STATUS),gl.getProgramInfoLog(program));
gl.useProgram(program);
const pos = gl.getAttribLocation(program, "p");
const buffer = gl.createBuffer();
gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([-.75,-.75,.75,-.75,0,.75]),gl.STATIC_DRAW);
gl.vertexAttribPointer(pos,2,gl.FLOAT,false,0,0);
gl.enableVertexAttribArray(pos);
gl.enable(gl.DEPTH_TEST);
gl.enable(gl.STENCIL_TEST);
gl.stencilFunc(gl.EQUAL,0,255);
gl.stencilOp(gl.KEEP,gl.KEEP,gl.INCR);
function draw() {
    gl.viewport(0,0,gl.drawingBufferWidth,gl.drawingBufferHeight);
    gl.clearColor(1,0,0,1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES,0,3);
    draws++;
}
function checkPixel(x,y,expected) {
    const data = new Uint8Array(4);
    gl.readPixels(x,y,1,1,gl.RGBA,gl.UNSIGNED_BYTE,data);
    check(data.join() === expected,[x,y,data.join(),expected]);
}
function verify() {
    check(!gl.isContextLost(),"lost");
    check(gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE,"incomplete");
    checkPixel(gl.drawingBufferWidth/2,gl.drawingBufferHeight/2,"0,255,0,255");
    checkPixel(1,1,"255,0,0,255");
    check(gl.getError() === gl.NO_ERROR,"GL error");
}
function canvasState() {
    return {version,attrs:gl.getContextAttributes(),width:gl.drawingBufferWidth,height:gl.drawingBufferHeight,
            visible:!document.hidden,failures,draws,returns,lost:gl.isContextLost()};
}
function exercise(resuming) {
    if (resuming) returns++;
    requestAnimationFrame(() => {
        if (verifyResume && keep) verify();
        draw();
        if (!resuming || verifyResume) verify();
        requestAnimationFrame(() => send(resuming ? 'return' : 'ready'));
    });
}
document.addEventListener("visibilitychange",() => {if (!document.hidden) exercise(true)});
exercise(false);
</script>"""


class Canvases(Journal):
    def respond(self, host, path):
        if path.startswith("/canvas/"):
            return 200, "text/html", PAGE, {"Cache-Control": "no-store"}
        return super().respond(host, path)


class GLPages(Measurements):
    def check_page(self, i, state, returns, visible=True, extra_draws=0):
        self.assertFalse(state["lost"] or state["failures"], state)
        self.assertEqual(state["version"], 1 + i % 2)
        self.assertEqual(state["visible"], visible, state)
        self.assertEqual((state["width"], state["height"]), (1280, 720))
        self.assertEqual(state["returns"], returns)
        self.assertEqual(state["draws"], 1 + returns + extra_draws)
        self.assertEqual(state["attrs"]["preserveDrawingBuffer"], i == 0)
        self.assertTrue(state["attrs"]["depth"] and state["attrs"]["stencil"], state)
        self.assertEqual(state["attrs"]["antialias"], i < 6, state)

    @contextlib.contextmanager
    def pages(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(Canvases()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(
                self.server, **self.local_profile, implicit_start=True, throttle_inactive=True)))
            count = 8
            sessions = []
            for i in range(count):
                begin = now()
                self.ok(self.m.browserctl("open", url=self.server.url(f"/canvas/{i}", f"canvas{i}.test"),
                                          where="tab" if i else "current"))
                self.server.event(i, "ready", begin)
                self.check_page(i, self.m.eval("canvasState()"), 0)
                sessions.append(self.m.active_session())
            yield sessions


class Graphics(GLPages):
    def test_return(self):
        with self.pages() as sessions:
            count = len(sessions)
            report(stage="webgl-live", n=count, **self.memory(0))
            report(stage="webgl-settled", n=count, **self.memory(14))
            self.check_page(0, self.m.eval("verify(); canvasState()", sessions[0]), 0, visible=False)
            before = self.sample()
            samples = []
            for round_number in range(1, 4):
                batch = []
                for i in range(count):
                    start = now()
                    self.ok(self.m.browserctl("focus", tab=i + 1))
                    batch.append(self.server.event(i, "return", start))
                    self.check_page(i, self.m.eval("canvasState()", sessions[i]), round_number)
                    time.sleep(.09)
                report(stage=f"webgl-cycle-{round_number}", switch=timings(batch), samples=batch)
                samples.extend(batch)
            after = self.sample()
            gpu_before, gpu_after = [
                {p["pid"] for p in sample["processes"] if p["kind"] == "gpu-process"}
                for sample in (before, after)
            ]
            self.assertTrue(gpu_before)
            self.assertSetEqual(gpu_before, gpu_after)
            self.resources("webgl-rotations", before, after)
            report(stage="webgl-return", switch=timings(samples), samples=samples, **self.memory(1))

            # Time an ordinary drawing pass above. Read pixels on the first
            # frame of a separate cycle after the hidden tabs have settled.
            time.sleep(2.5)
            for i, session in enumerate(sessions):
                # Libraries can query these properties while hidden, before
                # they issue any commands that recreate the drawing surface.
                if i in (3, 5):
                    self.m.eval("checkBindings(); true", session)
                original, idle = self.m.eval("[original,config()]", session)
                self.assertEqual(idle, original, f"framebuffer changed in tab {i}")
            for i, session in enumerate(sessions):
                self.m.eval("verifyResume = true", session)
                start = now()
                self.ok(self.m.browserctl("focus", tab=i + 1))
                self.server.event(i, "return", start)
                self.check_page(i, self.m.eval("canvasState()", session), 4)
            for i, session in enumerate(sessions):
                # Exercise a hidden context as well as a visible one. Retained
                # buffers must still contain the last frame before redrawing.
                state = self.m.eval("if (keep) verify(); draw(); verify(); canvasState()", session)
                self.check_page(i, state, 4, visible=i == count - 1, extra_draws=1)
            self.assertEqual(len(self.server.requests_to("/canvas/")), count)

# Only the first command on each hidden canvas tests the discarded state.
# A framebuffer query or an extra draw here could hide a failed restoration.
HIDDEN_READ = r"""
async operation => {
    const expected = keep ? '0,255,0,255' : '0,0,0,0';
    const x = canvas.width / 2, y = canvas.height / 2;
    const pixel = source => {
        const c = document.createElement('canvas').getContext('2d');
        c.drawImage(source, x, y, 1, 1, 0, 0, 1, 1);
        const actual = c.getImageData(0,0,1,1).data.join();
        check(actual === expected, ['2d copy', actual, expected]);
    };
    switch (operation) {
    case 'read':
        checkPixel(x, y, expected);
        break;
    case 'image':
        pixel(canvas);
        break;
    case 'bitmap': {
        const bitmap = await createImageBitmap(canvas);
        pixel(bitmap);
        bitmap.close();
        break;
    }
    case 'url': {
        const image = new Image();
        image.src = canvas.toDataURL();
        await image.decode();
        pixel(image);
        break;
    }
    case 'copy': {
        const texture = gl.createTexture();
        const target = gl.createFramebuffer();
        gl.bindTexture(gl.TEXTURE_2D, texture);
        if (version === 2) gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, target);
        gl.copyTexImage2D(gl.TEXTURE_2D, 0, gl.RGBA, x, y, 1, 1, 0);
        gl.bindFramebuffer(gl.FRAMEBUFFER, target);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
        checkPixel(0, 0, expected);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.deleteFramebuffer(target);
        gl.deleteTexture(texture);
        break;
    }
    case 'clear':
        gl.enable(gl.SCISSOR_TEST);
        gl.scissor(0, 0, 2, 2);
        gl.clearColor(0, 0, 1, 1);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.disable(gl.SCISSOR_TEST);
        checkPixel(0, 0, '0,0,255,255');
        checkPixel(x, y, expected);
        break;
    case 'same':
        // A no-op resize keeps the color of a retained drawing buffer.
        canvas.width = canvas.width;
        checkPixel(x, y, expected);
        break;
    case 'resize':
        canvas.width += 10;
        checkPixel(x, y, '0,0,0,0');
        canvas.width -= 10;
        checkPixel(x, y, '0,0,0,0');
        break;
    }
    check(gl.getError() === gl.NO_ERROR, operation + ' GL error');
    draw();
    verify();
    return canvasState();
}
"""


class Readbacks(GLPages):
    def test_hidden_readbacks(self):
        operations = ("read", "copy", "clear", "url", "image", "bitmap", "same", "resize")
        with self.pages() as sessions:
            for cycle in range(len(operations)):
                if cycle:
                    # Present the next test frame and hide each tab again.
                    for i in range(len(sessions)):
                        begin = now()
                        self.ok(self.m.browserctl("focus", tab=i + 1))
                        self.server.event(i, "return", begin)
                time.sleep(2.7)
                for i, session in enumerate(sessions[:-1]):
                    operation = operations[(i + cycle) % len(operations)]
                    with self.subTest(operation=operation, tab=i):
                        state = self.m.eval(f"({HIDDEN_READ})({json.dumps(operation)})", session)
                        self.check_page(i, state, cycle, visible=False, extra_draws=cycle + 1)
            self.assertEqual(len(self.server.requests_to("/canvas/")), len(sessions))
