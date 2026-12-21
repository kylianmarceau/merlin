"""Run unmodified local BrowserBench suites on isolated Merlin copies.

Use scripts/run_e2e_tests.sh probe_browserbench or select a single method.
The default directory is the pinned Chromium src/third_party checkout.
These are paired development measurements in the background E2E window.
Keep them separate from official full-screen scores. Stop compilers first.
The blocker runs with its packaged rules. Disable background update jobs
in both profiles to keep list downloads out of the timed workload.
The memory figures are separate macOS process-tree readings taken alongside
the suites. A sampled high is a lower bound on peak footprint.
"""
from __future__ import annotations

import contextlib
import functools
import http.server
import json
import os
import statistics
import threading
import time
from pathlib import Path

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report
from probe_runtime import Measurements

SUITES = Path(os.environ.get("CHROMIUM_SRC", Path.home() / "chromium/src")) / "third_party"


class BenchmarkServer(http.server.ThreadingHTTPServer):
    # Speedometer loads groups of modules in parallel. The five-connection
    # default on macOS Python can reset a request and strand the suite.
    request_queue_size = 128


class Handler(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".mjs": "text/javascript", ".wasm": "application/wasm", ".z": "application/octet-stream"}

    def log_message(self, fmt, *args):
        pass

    def send_head(self):
        path = Path(self.translate_path(self.path)).resolve()
        if not path.is_relative_to(Path(self.directory).resolve()) or ".git" in path.parts:
            self.send_error(404)
            return None
        return super().send_head()

    def list_directory(self, path):
        self.send_error(404)
        return None


class BrowserBench(Measurements):
    def measure(self, suite, directory, selector, confidence=None, manual=False):
        root = SUITES / directory
        self.assertTrue((root / "index.html").is_file(), f"Missing {root}")
        factory = functools.partial(Handler, directory=root)
        with contextlib.ExitStack() as cleanup:
            server = cleanup.enter_context(BenchmarkServer(("127.0.0.1", 0), factory))
            threading.Thread(target=server.serve_forever, daemon=True).start()
            cleanup.callback(server.shutdown)
            fixtures = cleanup.enter_context(contextlib.closing(PageServer()))
            # A Start-only bookmarks bar would resize the viewport on first
            # paint, after suites have already started measuring.
            browser = cleanup.enter_context(contextlib.closing(
                Merlin(fixtures, shell_preferences={"showBookmarks": "off"},
                       preferences=self.fixed_lists,
                       extra_args=["--disable-background-networking", "--disable-component-update"])))
            self.m = browser
            settings = browser.shell_call("settings.get")["result"]["adblock"]
            self.assertTrue(settings["enabled"])
            self.assertFalse(settings["automatic"])
            # Settle the initial window and real web viewport before a suite
            # with automatic start gets a chance to measure the empty view.
            browser.open("/doc")
            time.sleep(3)
            url = f"http://127.0.0.1:{server.server_port}/"
            if not manual:
                url += "?startAutomatically=true"
            answer = browser.browserctl("open", url=url, where="current")
            self.assertTrue(answer.get("ok"), answer)
            session = wait_until(lambda: next((browser.cdp.session_for(p["targetId"]) for p in browser.cdp.pages()
                                               if p["url"].startswith(url)), None), message=suite)

            def evaluate(expression):
                return browser.eval(expression, session)

            # Target.getTargets can show a pending URL while the initial
            # 100x100 empty document is still answering DevTools calls.
            wait_until(lambda: evaluate(f"location.href.startsWith({json.dumps(url)}) && "
                                        "document.readyState === 'complete' && document.title && innerWidth > 100"),
                       timeout=90, message="benchmark page")
            settings = evaluate("[document.title,innerWidth,innerHeight,devicePixelRatio,document.visibilityState]")
            report(suite=suite, environment=settings)
            self.assertEqual(settings[-1], "visible")
            browser.cdp.call("Log.enable", session=session)
            processes = browser.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
            root_pid = next(p["id"] for p in processes if p["type"] == "browser")
            if manual:
                wait_until(lambda: evaluate("window.benchmarkController && !document.querySelector('#start-button').disabled"),
                           message="MotionMark ready")
                evaluate("benchmarkController.startBenchmark(); true")
            start = time.monotonic()
            footprints = []
            first_active = last_active = None
            # A six-second interval yielded only two samples on Speedometer.
            # Read the kernel ledgers between polls without waking page JS.
            # Keep only intervals for which the score was still pending.
            period = 1 if suite.startswith("Speedometer ") else 6
            while time.monotonic() - start < 1800:
                interval = time.monotonic()
                batch = []
                for elapsed in range(period, 7, period):
                    time.sleep(max(0, interval + elapsed - time.monotonic()))
                    reading = self.sample(root_pid)
                    if first_active is None:
                        first_active = reading
                    sample = reading["processes"]
                    self.assertTrue(any(p["pid"] == root_pid for p in sample))
                    batch.append(round(sum(p["footprint"] for p in sample) / 2**20, 2))
                score = evaluate(f"document.querySelector('{selector}')?.textContent.trim() || ''")
                failures = [event["params"]["entry"]["text"] for event in browser.cdp.events
                            if event.get("method") == "Log.entryAdded" and event.get("sessionId") == session
                            and "net::ERR_CONNECTION" in event["params"]["entry"]["text"]]
                self.assertFalse(failures, f"{suite} local asset failed to load")
                if score:
                    detail = evaluate(f"document.querySelector('{confidence}')?.textContent.trim()") if confidence else None
                    # MotionMark appends the measured display cadence.
                    number, _, cadence = score.partition(" @ ")
                    value = float(number.replace(",", ""))
                    self.assertGreater(value, 0)
                    self.assertEqual(evaluate("[innerWidth,innerHeight,devicePixelRatio,document.visibilityState]"),
                                     settings[1:], "viewport changed during measurement")
                    if last_active is not None and first_active is not last_active:
                        # Reuse the footprint samples without making a single
                        # extra call to DevTools or the macOS process meter.
                        # Exclude the last interval, which can include idle time.
                        stage = suite.split()[0].lower() + "-active"
                        self.resources(stage, first_active, last_active)
                    report(suite=suite, score=value, detail=detail, cadence=cadence or None, environment=settings,
                           sample_seconds=period, sampled_mib=footprints,
                           median_mib=statistics.median(footprints) if footprints else None,
                           high_mib=max(footprints, default=None), after_mib=self.memory(2))
                    return
                last_active = reading
                footprints.extend(batch)
                error = evaluate("document.querySelector('#status.error')?.textContent")
                self.assertFalse(error, error)
            self.fail(f"{suite} did not finish")

    def test_speedometer(self):
        self.measure("Speedometer 3.1", "speedometer/v3.1", "#result-number", "#confidence-number")

    def test_jetstream(self):
        self.measure("JetStream 3.0", "jetstream/v3.0", "#result-summary.done .score")

    def test_motionmark(self):
        self.measure("MotionMark 1.3.1", "blink/perf_tests/MotionMark", "#results .score",
                     "#results .confidence", manual=True)
