"""Offline regressions for Stable identity checks and browser-suite selection."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import check_upstream

ROOT = Path(__file__).resolve().parents[1]
PIN = "157.0.8103.26"
COMMIT = "a" * 40


class UpstreamCheckerTest(unittest.TestCase):
    def run_check(self, version=PIN, commit=COMMIT, *, json_output=False,
                  channel="Stable", platform="Mac", failure=None):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "UPSTREAM_PIN").write_text(f"tag: {PIN}\ncommit: {COMMIT}\n")
            payload = [{"version": version, "channel": channel,
                        "platform": platform, "hashes": {"chromium": commit}}]
            output, errors = io.StringIO(), io.StringIO()
            with (mock.patch.object(check_upstream, "ROOT", root),
                  mock.patch.object(sys, "argv", ["check_upstream.py"] +
                                    (["--json"] if json_output else [])),
                  mock.patch.object(check_upstream.urllib.request, "urlopen",
                                    side_effect=failure,
                                    return_value=io.BytesIO(json.dumps(payload).encode())),
                  contextlib.redirect_stdout(output),
                  contextlib.redirect_stderr(errors)):
                code = check_upstream.main()
            return code, output.getvalue(), errors.getvalue()

    def test_only_exact_version_and_commit_are_current(self):
        code, output, errors = self.run_check()
        self.assertEqual(code, 0)
        self.assertIn("matches current Mac Stable", output)
        self.assertEqual(errors, "")

    def test_behind_needs_an_update(self):
        code, output, _ = self.run_check("157.0.8103.40")
        self.assertEqual(code, 1)
        self.assertIn("Rebase due", output)

    def test_ahead_is_not_misreported_as_current(self):
        code, output, _ = self.run_check("156.0.8078.80")
        self.assertEqual(code, 2)
        self.assertIn("ahead", output)
        self.assertNotIn("Up to date", output)

    def test_same_version_with_different_commit_is_unconfirmed(self):
        code, output, _ = self.run_check(commit="b" * 40)
        self.assertEqual(code, 2)
        self.assertIn("Commit mismatch", output)

    def test_json_preserves_rebase_signal_and_exposes_identity(self):
        for version, commit, status, expected_code in [
            (PIN, COMMIT, "current", 0),
            ("157.0.8103.40", "b" * 40, "behind", 1),
            ("156.0.8078.80", "b" * 40, "ahead", 2),
            (PIN, "b" * 40, "commit_mismatch", 2),
        ]:
            with self.subTest(status=status):
                code, output, _ = self.run_check(version, commit, json_output=True)
                result = json.loads(output)
                self.assertEqual(code, expected_code)
                self.assertEqual(result["status"], status)
                self.assertEqual(result["rebase_due"], status == "behind")
                self.assertEqual(result["pinned_commit"], COMMIT)

    def test_wrong_channel_platform_and_missing_identity_fail_closed(self):
        for kwargs in [{"channel": "Beta"}, {"platform": "Windows"},
                       {"commit": ""}, {"version": "not-a-version"}]:
            with self.subTest(kwargs=kwargs):
                code, output, errors = self.run_check(json_output=True, **kwargs)
                self.assertEqual(code, 2)
                self.assertEqual(json.loads(output)["status"], "error")
                self.assertIsNone(json.loads(output)["rebase_due"])
                self.assertIn("could not check", errors)

    def test_another_pin_file_can_be_checked(self):
        with tempfile.TemporaryDirectory() as temp:
            other = Path(temp) / "PIN"
            other.write_text(f"tag: 1.0.0.0\ncommit: {COMMIT}\n")
            with mock.patch.object(sys, "argv", ["check_upstream.py", "--pin", str(other)]):
                self.assertEqual(check_upstream.pinned(), ("1.0.0.0", COMMIT))

    def test_network_failure_is_not_a_successful_check(self):
        code, output, _ = self.run_check(json_output=True, failure=OSError("offline"))
        self.assertEqual(code, 2)
        self.assertEqual(json.loads(output)["status"], "error")

    def test_newest_stable_is_selected_numerically(self):
        payload = [{"version": v, "channel": "Stable", "platform": "Mac",
                    "hashes": {"chromium": c}} for v, c in
                   [("157.0.8103.9", "b" * 40), (PIN, COMMIT)]]
        with mock.patch.object(check_upstream.urllib.request, "urlopen",
                               return_value=io.BytesIO(json.dumps(payload).encode())):
            self.assertEqual(check_upstream.latest(), (PIN, COMMIT))


class BrowserRunnerTest(unittest.TestCase):
    def run_runner(self, *args, out="out/Modal", standalone=False):
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / "src" / out / "browser_tests"
            binary.parent.mkdir(parents=True)
            binary.write_text("#!/usr/bin/env python3\nimport json, os, sys\n"
                              "print(json.dumps({'args': sys.argv[1:], 'binary': os.path.basename(sys.argv[0])}))\n")
            binary.chmod(0o755)
            if standalone:
                binary.with_name("merlin_adblock_browser_tests").symlink_to(binary)
            result = subprocess.run(
                ["/bin/bash", str(ROOT / "scripts/run_browser_tests.sh"), *args],
                env={**os.environ, "CHROMIUM_DIR": directory, "MERLIN_BROWSER_TESTS_OUT": out},
                capture_output=True, text=True, check=True)
            return json.loads(result.stdout)

    def test_default_runs_the_merlin_suite_with_merlin_defaults(self):
        result = self.run_runner()
        filters = next(a.split("=", 1)[1] for a in result["args"]
                       if a.startswith("--gtest_filter="))
        self.assertEqual(filters, "MerlinAdblock*BrowserTest.*")
        self.assertNotIn("--modal-browser-upstream-defaults", result["args"])
        self.assertNotIn("--disable-features=MerlinAdblock", result["args"])

    def test_dedicated_binary_in_a_release_build_only_handles_merlin_suites(self):
        self.assertEqual(self.run_runner(out="out/Release", standalone=True)["binary"],
                         "merlin_adblock_browser_tests")
        mixed = self.run_runner("MerlinAdblockBrowserTest.*:BrowserViewTest.*", out="out/Release", standalone=True)
        self.assertEqual(mixed["binary"], "browser_tests")

    def test_explicit_merlin_suite_keeps_merlin_defaults_and_extra_arguments(self):
        result = self.run_runner("MerlinAdblockBrowserTest.*", "--gtest_repeat=2")
        self.assertNotIn("--modal-browser-upstream-defaults", result["args"])
        self.assertIn("--gtest_repeat=2", result["args"])

    def test_upstream_geometry_settings_remain_suite_specific(self):
        find = self.run_runner("FindInPageControllerTest.*")["args"]
        view = self.run_runner("BrowserViewTest.*")["args"]
        self.assertIn("--modal-browser-upstream-defaults", find)
        self.assertIn("--window-size=1280,900", find)
        self.assertIn("--modal-browser-upstream-defaults", view)
        self.assertFalse(any(a.startswith("--window-size=") for a in view))

    def test_upstream_suites_run_without_the_ad_blocker(self):
        args = self.run_runner("BrowserViewTest.*")["args"]
        self.assertIn("--disable-features=MerlinAdblock", args)


@unittest.skipUnless(sys.platform == "darwin", "uses the macOS process ledger")
class ProcessLedgerTest(unittest.TestCase):
    def test_helpers_belong_to_only_their_own_bundle_and_process_kind(self):
        with tempfile.TemporaryDirectory() as directory, contextlib.ExitStack() as cleanup:
            root = Path(directory).resolve()
            app = root / "Merlin.app"
            meter = root / "meter"
            subprocess.run(["xcrun", "clang", "-O2", "-Wall", "-Wextra", "-Werror",
                            ROOT / "scripts/final_bench/probe.c", "-o", meter], check=True)

            # Finish the entire bundle before launching any part of it.
            # macOS may reject a write into an already running app. Use a
            # small local executable so we can also wait for actual startup.
            paths = [app / "Merlin", app / "Helpers/chrome_crashpad_handler", root / "Merlin.app-backup/Merlin"]
            source = b"""#include <stdio.h>
#include <unistd.h>
int main(void) {
    puts("ready");
    fflush(stdout);
    sleep(30);
    return 0;
}
"""
            for path in paths:
                path.parent.mkdir(parents=True, exist_ok=True)
                subprocess.run(["xcrun", "clang", "-x", "c", "-", "-o", path], input=source, check=True)

            def sleeper(path):
                child = cleanup.enter_context(subprocess.Popen([path], stdout=subprocess.PIPE))
                cleanup.callback(child.terminate)
                self.assertEqual(child.stdout.readline(), b"ready\n", path)
                return child.pid

            browser, crashpad, other = map(sleeper, paths)
            report = json.loads(subprocess.check_output([meter, app, str(browser)]))
            found = {row["pid"]: row["kind"] for row in report["processes"]}
            self.assertEqual(found[browser], "browser")
            self.assertEqual(found[crashpad], "crashpad")
            self.assertNotIn(other, found)
            for row in report["processes"]:
                for counter in ("instructions", "cycles", "pinstructions", "pcycles"):
                    self.assertGreaterEqual(row[counter], 0)


class PairedBenchmarksTest(unittest.TestCase):
    def setUp(self):
        with mock.patch.object(sys, "path", [str(ROOT / "tests/e2e"), *sys.path]):
            import compare_standard
            import probe_desktop_memory
        self.bench = compare_standard
        self.memory = probe_desktop_memory
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "base-1-web.log"
        self.ids = ("AA (arm64)", "BB (arm64)")
        self.header = "  host:      AA (arm64)\n  framework: BB (arm64)\n"
        self.rows = [json.dumps({"suite": suite, "score": 20, "cadence": None,
                                 "environment": ["title", 1200, 900, 2, "visible"]})
                     for suite in sorted(self.bench.SUITES)]

    def run_group(self, ids=None):
        self.bench.run_measurement("runner", self.path, "web", "app", ids or self.ids, {})

    def test_interruption_leaves_only_a_partial_log_and_resume_checks_build(self):
        def finish(*args, stdout, **kwargs):
            stdout.write(self.header + "\n".join(self.rows) + "\nOK\n")

        with mock.patch.object(subprocess, "run") as run:
            run.side_effect = subprocess.CalledProcessError(1, ["runner"])
            with self.assertRaises(subprocess.CalledProcessError):
                self.run_group()
            self.assertFalse(self.path.exists())
            self.assertEqual(len(list(self.path.parent.glob("*.partial-*"))), 1)
            run.side_effect = finish
            self.run_group()
            self.run_group()
            with self.assertRaises(ValueError):
                self.run_group(("CC (arm64)", self.ids[1]))
            self.assertEqual(run.call_count, 2)

    def test_incomplete_duplicate_or_changed_environment_is_rejected(self):
        for rows in (self.rows[:2], self.rows + self.rows[:1],
                     [row.replace("visible", "hidden") for row in self.rows]):
            self.path.write_text(self.header + "\n".join(rows) + "\nOK\n")
            with self.assertRaises(ValueError):
                self.run_group()
        self.path.write_text(self.header + "\n".join(self.rows) + "\nOK\n")
        settings = {}
        self.bench.measurements(self.path, "web", settings)
        self.path.write_text(self.path.read_text().replace("1200", "1210"))
        with self.assertRaises(ValueError):
            self.bench.measurements(self.path, "web", settings)

    def test_cannot_mix_browserbench_sampling_intervals(self):
        self.path.write_text(self.header + "\n".join(self.rows) + "\nOK\n")
        settings = {}
        self.bench.measurements(self.path, "web", settings)
        changed = [dict(json.loads(row), sample_seconds=1) for row in self.rows]
        self.path.write_text(self.header + "\n".join(map(json.dumps, changed)) + "\nOK\n")
        with self.assertRaisesRegex(ValueError, "sampling interval"):
            self.bench.measurements(self.path, "web", settings)

    def write_memory_stories(self, target="WebGL", **change):
        rows = []
        for key in self.bench.STORIES:
            row = {"stage": "memory.desktop", "story": key, "private_bytes": 2**20,
                   "viewport": [1080, 844, 2], "visible": True}
            if key in self.bench.CANVASES:
                row["pixels"] = [1080, 844]
            if key == "WebWorker":
                row["complete"] = True
            else:
                row["animated"] = True
            if key == "TrivialAnimationPageSharedPageState":
                row["decoded"] = True
            if target in key:
                row.update(change)
            rows.append(json.dumps(row))
        self.path.write_text(self.header + "\n".join(rows) + "\nOK\n")

    def test_resume_keeps_the_requested_memory_stories(self):
        self.write_memory_stories()
        self.assertTrue(self.bench.measurements(self.path, "tm", {}))
        with self.assertRaises(ValueError):
            self.bench.measurements(self.path, "tm", {"stories": self.bench.WITH_GIF})

    def test_compare_keeps_the_same_initial_page(self):
        settings = {}
        self.write_memory_stories(target="", view_attached=True)
        self.assertTrue(self.bench.measurements(self.path, "tm", settings))
        for value in (False, 1, None):
            self.write_memory_stories(target="", view_attached=value)
            with self.assertRaisesRegex(ValueError, "initial page"):
                self.bench.measurements(self.path, "tm", settings)
        self.write_memory_stories()
        with self.assertRaisesRegex(ValueError, "initial page"):
            self.bench.measurements(self.path, "tm", settings)
        self.write_memory_stories(view_attached=True)
        with self.assertRaisesRegex(ValueError, "initial page"):
            self.bench.measurements(self.path, "tm", {})

    def test_retry_uses_the_common_viewport_even_if_the_first_page_is_an_outlier(self):
        sizes = {
            "WebGL": {"viewport": [1000, 744, 2], "pixels": [1000, 744]},
            "Canvas": {"viewport": [1080, 844, 2], "pixels": [1080, 844]},
            "Animation": {"viewport": [1080, 844, 2]},
            "Scrolling": {"viewport": [1080, 844, 1]},
            "BlurAnimation": {"viewport": [1080, 844, 2], "pixels": [100, 100]},
            "FullscreenVideo": {"viewport": [1600, 1000, 2]},
        }
        expected = self.memory.regular_viewport(sizes)
        self.assertEqual(expected, [1080, 844, 2])
        mismatches = [k for k, v in sizes.items() if self.memory.size_mismatch(k, v, expected)]
        self.assertEqual(mismatches, ["WebGL", "Scrolling", "BlurAnimation"])
        self.assertIsNone(self.memory.regular_viewport({"WebGL": {"viewport": [100, 100, 2]}}))
        self.assertFalse(self.memory.size_mismatch("WebGL", sizes["Canvas"], expected))

    def test_cannot_compare_partial_or_inactive_canvases(self):
        for change in (dict(pixels=[100, 100]), dict(viewport=[1080, 844, 1]), dict(visible=False),
                       dict(animated=False), dict(pixels=None), dict(viewport=None),
                       dict(viewport=[1080, 844, 0]), dict(viewport=[None, 844, 2])):
            self.write_memory_stories(**change)
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "canvas"):
                self.bench.measurements(self.path, "tm", {})

    def test_requires_matching_views_and_running_stories_outside_canvas(self):
        for target, change in (("Scrolling", dict(viewport=[100, 100, 2])),
                               ("Scrolling", dict(animated=False)),
                               ("BlinkingCursor", dict(visible=False)),
                               ("BlinkingCursor", dict(viewport=[1080, 844, 1])),
                               ("TrivialAnimation", dict(decoded=False)),
                               ("WebWorker", dict(complete=False))):
            self.write_memory_stories(target, **change)
            with self.subTest(target=target, change=change), self.assertRaises(ValueError):
                self.bench.measurements(self.path, "tm", {})

    def test_media_must_be_visible_and_decoded_or_playing_fullscreen(self):
        view = dict(viewport=[1080, 844, 2], visible=True)
        gif, video = "TrivialGifPageSharedPageState", "TrivialFullscreenVideoPageSharedPageState"
        self.assertTrue(self.bench.valid_story(gif, dict(view, decoded=True)))
        self.assertFalse(self.bench.valid_story(gif, dict(view, decoded=False)))
        self.assertTrue(self.bench.valid_story(video, dict(view, playing=True, fullscreen=True)))
        self.assertFalse(self.bench.valid_story(video, dict(view, playing=True, fullscreen=False)))


if __name__ == "__main__":
    unittest.main()
