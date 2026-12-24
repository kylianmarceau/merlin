"""Time the first Control-T stroke as the tab strip grows.

The host times both synchronous key handling and selection in GPUI's
accessibility tree. Escape after each sample to exercise the live editing
mode check every time. The preview's time includes the moment a first
stroke waits, so that a quick one never flashes it. Use native Start tabs between five loaded pages.
"""
from __future__ import annotations

import time

from probe_efficiency import report, timings
from test_shortcuts import WindowKeysCase


class FirstStroke(WindowKeysCase):
    def measure(self, stage, count):
        self.assertEqual(len(self.browser.tabs()), count)
        current = self.browser.active_tab()["id"]
        time.sleep(2)
        handled, highlighted = [], []
        for _ in range(20):
            self.shortcut("ctrl-down")
            answer = self.pointer("t-latency Alpha")
            self.shortcut("escape ctrl-up")
            self.assertNotEqual(answer, "no highlight")
            handler, preview = map(float, answer.split())
            handled.append(handler)
            highlighted.append(preview)
            self.wait(lambda: not self.drawn("Cancel tab switch"), "the switcher to close")
        self.assertEqual(self.browser.active_tab()["id"], current)
        report(stage=stage, n=count, handler=timings(handled), preview=timings(highlighted))

    def test_control_t(self):
        self.open_tabs()
        self.measure("control-t-small", 4)
        for _ in range(160):
            response = self.browser.shell_call("tabs.create", {})
            self.assertTrue(response.get("ok"), response)
        self.browser.open("/icon-page?name=Last")
        self.active("Last")
        self.measure("control-t-large", 164)
