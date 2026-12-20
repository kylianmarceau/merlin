"""Measure memory and load time across same-origin embedded frames.

Run scripts/run_e2e_tests.sh probe_frames with the bundled rules enabled.
The first 32 children are initial empty documents, the next 32 are srcdoc.
Check both hidden and visible elements before measuring post-removal memory.
"""
from __future__ import annotations

import contextlib
import time

from merlin_e2e import Merlin, PageServer
from probe_efficiency import report
from probe_runtime import Measurements


class Frames(Measurements):
    def test_frames(self):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(PageServer()))
            self.m = cleanup.enter_context(contextlib.closing(Merlin(self.server, throttle_inactive=True)))
            self.m.open("/doc", "frames.test")
            time.sleep(2)
            self.m.eval("""(() => {
                const frames = [];
                window.fill = async (count, useSrcdoc) => {
                    const start = performance.now();
                    const loads = [];
                    for (let i = 0; i < count; ++i) {
                        const child = document.createElement('iframe');
                        const markup = '<!doctype html><body><span class="Billboard-ad">Sponsor</span><em>Stay</em>';
                        if (useSrcdoc) {
                            loads.push(new Promise(done => child.onload = done));
                            child.srcdoc = markup;
                        }
                        child.width = 100;
                        child.height = 36;
                        document.body.appendChild(child);
                        if (!useSrcdoc) child.contentDocument.body.innerHTML = markup;
                        frames.push(child);
                    }
                    await Promise.all(loads);
                    await new Promise(requestAnimationFrame);
                    await new Promise(requestAnimationFrame);
                    return performance.now() - start;
                };
                window.counts = () => {
                    const styles = frames.map(({contentWindow: w}) => ['span', 'em'].map(tag => {
                        const el = w.document.querySelector(tag);
                        return el && w.getComputedStyle(el).display;
                    }));
                    return [styles.filter(a => a[0] === 'none').length, styles.filter(a => a[1] === 'inline').length];
                };
                window.removeAll = () => {
                    for (const frame of frames) frame.remove();
                    frames.length = 0;
                };
                return true;
            })()""")
            report(stage="frames-start", n=0, **self.memory(2))
            for total, mode in [(32, "false"), (64, "true")]:
                ms = self.m.eval(f"fill(32, {mode})")
                row = self.memory(4)
                visible = self.m.eval("counts()")
                report(stage="frames-live", n=total, css=visible, ms=round(ms, 2), **row)
                self.assertEqual(visible, [total, total])
            self.m.eval("removeAll()")
            report(stage="frames-closed", n=0, **self.memory(7))
