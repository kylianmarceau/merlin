"""Run Chromium memory.desktop stories with Telemetry.

scripts/run_e2e_tests.sh probe_desktop_memory

Needs the pinned Chromium checkout and depot_tools on PATH. Enable the
GIF with MERLIN_TELEMETRY_MEDIA=gif or both media stories with
MERLIN_TELEMETRY_MEDIA=1 after fetching the fixtures (see README.md).
Use one pass per invocation so
builds can be interleaved. The driver forces GC before measuring Chrome's
OS-reported private footprint. Compare these readings separately from
probe_runtime, which uses the macOS process ledger during normal browsing.
"""
from __future__ import annotations

from collections import Counter
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


PAGES = {"Trivial" + page + "PageSharedPageState": page for page in (
    "Scrolling", "BlinkingCursor", "Canvas", "WebGL", "BlurAnimation", "Animation"
)}
PAGES["WebWorker"] = "WebWorker"
STORIES = list(PAGES)
CANVASES = {story for story, page in PAGES.items() if page in ("WebGL", "Canvas", "BlurAnimation")}
MEDIA = {"FullscreenVideo": "road_trip_640_480.mp4", "Gif": "bunny.gif"}


def attach_view_requested():
    choice = os.environ.get("MERLIN_TELEMETRY_ATTACH", "0")
    if choice not in ("0", "1"):
        raise ValueError("Choose 0 or 1 for MERLIN_TELEMETRY_ATTACH.")
    return choice == "1"


def regular_viewport(states):
    """Choose the most frequent window geometry without reading any scores."""
    sizes = Counter(tuple(state["viewport"]) for page, state in states.items()
                    if page != "FullscreenVideo" and min(state["viewport"][:2]) > 100)
    return list(sizes.most_common(1)[0][0]) if sizes else None


def size_mismatch(page, state, expected):
    viewport = state["viewport"]
    return (min(viewport[:2]) <= 100 or
            state.get("pixels", viewport[:2]) != viewport[:2] or
            (page != "FullscreenVideo" and expected is not None and viewport != expected))


def valid_story(story, row):
    """Apply the same checks to fresh measurements and any resumed logs."""
    viewport = row.get("viewport")
    if (row.get("visible") is not True or not isinstance(viewport, list) or len(viewport) != 3 or
            not all(type(v) in (float, int) and math.isfinite(v) and v > 0 for v in viewport) or
            min(viewport[:2]) <= 100):
        return False
    if story in CANVASES and row.get("pixels") != viewport[:2]:
        return False
    if story == "WebWorker":
        return row.get("complete") is True
    if story == "TrivialGifPageSharedPageState":
        return row.get("decoded") is True
    if story == "TrivialFullscreenVideoPageSharedPageState":
        return row.get("playing") is True and row.get("fullscreen") is True
    if PAGES.get(story) == "Animation" and row.get("decoded") is not True:
        return False
    return story in PAGES and row.get("animated") is True


def run_telemetry():
    # Run inside Chromium's vpython.
    # Telemetry normally asks macOS to bring the test browser to the
    # front. Keep focus with the user, as in the other Merlin probes.
    perf = Path.cwd() / "tools/perf"
    sys.path.insert(0, str(perf))
    from chrome_telemetry_build import chromium_config
    from core import benchmark_runner
    from telemetry.internal.actions.action_runner import ActionRunner
    from telemetry.internal.backends.chrome import desktop_browser_backend

    sys.argv[0] = str(perf / "run_benchmark")
    config = json.loads(os.environ["MERLIN_TELEMETRY_LAUNCH"])
    app = Path(config["app"])
    binary = str(app / "Contents/MacOS/Merlin")

    # Older builds attach the page view only after the first real document
    # commits. Sleeping on Start cannot make those canvases full size.
    # Optionally give each tab a neutral document before the original
    # navigation. Leave the benchmark pages and their measurements intact.
    attached = set()
    if config["attach"]:
        navigate = ActionRunner.Navigate

        def navigate_from_page(self, url, *args, **kwargs):
            if id(self.tab) not in attached:
                navigate(self, "data:text/html,<!doctype html><title>Viewport</title>")
                self.WaitForJavaScriptCondition(
                    "document.title === 'Viewport' && innerWidth > 100 && innerHeight > 100 && !document.hidden",
                    timeout=10)
                attached.add(id(self.tab))
            return navigate(self, url, *args, **kwargs)

        ActionRunner.Navigate = navigate_from_page

    measure = ActionRunner.MeasureMemory

    def verify_page(self, *args, **kwargs):
        # Inspect the page after the unmodified measurement. A working
        # video can still fail to enter fullscreen in a hidden window.
        result = measure(self, *args, **kwargs)
        state = self.EvaluateJavaScript("""(() => {
            const view = {viewport: [innerWidth, innerHeight, devicePixelRatio], visible: !document.hidden};
            const page = {
              'trivial_webgl.html': 'WebGL',
              'trivial_canvas.html': 'Canvas',
              'trivial_blur_animation.html': 'BlurAnimation'
            }[location.pathname.split('/').pop()];
            if (page) {
                const c = document.querySelector('canvas'), gl = window.gl;
                const pixels = page === 'WebGL'
                    ? gl && !gl.isContextLost() && [gl.drawingBufferWidth, gl.drawingBufferHeight]
                    : c && window.ctx && [c.width, c.height];
                return {...view, page, pixels: pixels || null, frame: window.rColor,
                        animated: c && c.getAnimations().some(a => a.playState === 'running')};
            }
            if (location.pathname.endsWith('/trivial_scrolling_page.html'))
                return {...view, page: 'Scrolling', frame: window.total};
            if (location.pathname.endsWith('/trivial_animation.html')) {
                const img = document.getElementById('the_image');
                return {...view, page: 'Animation', frame: window.offset,
                        decoded: !!img && img.complete && img.naturalWidth > 0};
            }
            if (location.pathname.endsWith('/trivial_blinking_cursor.html'))
                return {...view, page: 'BlinkingCursor',
                        animated: document.getAnimations().some(a => a.playState === 'running')};
            if (new URL(location.href).searchParams.get('workers') === '1000')
                return {...view, page: 'WebWorker', complete: done && index === 1000};
            if (location.pathname.endsWith('/trivial_fullscreen_video.html')) {
                const v = document.querySelector('video');
                return {...view, page: 'FullscreenVideo', fullscreen: !!v && document.fullscreenElement === v,
                        playing: !!v && !v.paused && !v.error && v.currentTime > 0 && v.readyState >= 2};
            }
            if (location.pathname.endsWith('/trivial_gif.html')) {
                const img = document.querySelector('img');
                return {...view, page: 'Gif', decoded: !!img && img.complete && img.naturalWidth > 0};
            }
            return null;
        })()""")
        if state:
            state["view_attached"] = id(self.tab) in attached
            attached.discard(id(self.tab))
            frame = state.pop("frame", None)
            if frame is not None:
                variable = {"Scrolling": "window.total", "Animation": "window.offset"}.get(state["page"], "window.rColor")
                state.setdefault("animated", False)
                for _ in range(10):
                    self.Wait(.05)
                    if self.EvaluateJavaScript(variable) != frame:
                        state["animated"] = True
                        break
            with open(config["checks"], "a") as stream:
                print(json.dumps(state), file=stream)
        return result

    ActionRunner.MeasureMemory = verify_page

    class BackgroundLaunch:
        def __getattr__(self, name):
            return getattr(subprocess, name)

        def check_call(self, argv, *args, **kwargs):
            if argv[:4] == ["defaults", "write", "-app", str(app)]:
                argv = argv[:2] + [config["domain"]] + argv[4:]
            return subprocess.check_call(argv, *args, **kwargs)

        def Popen(self, argv, *args, **kwargs):
            if argv == ["osascript", "-e", f'tell application "{binary}" to activate']:
                return None
            if argv[:6] == ["open", "-n", "-W", "-a", binary, "--args"]:
                if not any(flag.startswith("--user-data-dir=") and flag.split("=", 1)[1] for flag in argv):
                    raise RuntimeError("Telemetry did not supply a temporary browser profile")
                cmd = ["open", "-g", "-j", "-n", "-W", "-a", str(app)]
                for key, value in config["env"].items():
                    cmd.extend(["--env", f"{key}={value}"])
                argv = cmd + argv[5:]
            elif binary in argv or argv[0] == "open":
                raise RuntimeError("Unexpected Telemetry launch command for the test browser")
            return subprocess.Popen(argv, *args, **kwargs)

    # Scope the launch adaptation to the desktop backend in this child.
    desktop_browser_backend.subprocess = BackgroundLaunch()
    sys.exit(benchmark_runner.main(chromium_config.GetDefaultChromiumConfig()))


class MemoryDesktop(unittest.TestCase):
    def test_local_stories(self):
        from merlin_e2e import app_path
        from probe_efficiency import report

        src = Path(os.environ.get("CHROMIUM_SRC", "~/chromium/src")).expanduser().resolve()
        media = os.environ.get("MERLIN_TELEMETRY_MEDIA", "0")
        self.assertIn(media, ("0", "gif", "1"))
        selected = PAGES.copy()
        if media != "0":
            folder = src / "tools/perf/page_sets/trivial_sites"
            for page, file in MEDIA.items():
                if media == "gif" and page != "Gif":
                    continue
                # Telemetry can still return a number for a page with broken
                # media. Only use the two fixtures matching this Chromium pin.
                self.assertEqual(hashlib.sha1((folder / file).read_bytes()).hexdigest(),
                                 (folder / (file + ".sha1")).read_text().strip(), file)
                story = f"Trivial{page}PageSharedPageState"
                selected[story] = page
        app = app_path()
        stories = list(selected)
        expected = None
        # The pinned pages size their canvas once. Older builds can commit
        # while the initial view is still 100x100. Only retry size mismatches,
        # in a fresh profile, without consulting the memory reading.
        for attempt in range(1, 6):
            results, breakdown, states = self.measure(src, app, stories)
            # A single story can also launch in a different window size.
            # Keep the original target when retrying that story alone.
            expected = expected or regular_viewport(states)
            retry = []
            for story in stories:
                self.assertGreater(results[story], 0)
                page = selected[story]
                state = states[page]
                self.assertIs(state["view_attached"], attach_view_requested(), story)
                if size_mismatch(page, state, expected):
                    report(stage="memory.desktop-size-mismatch", story=story, attempt=attempt,
                           expected_viewport=expected, **state)
                    retry.append(story)
                    continue
                if page in MEDIA and not valid_story(story, state):
                    report(stage="memory.desktop-excluded", story=story, **state)
                    continue
                self.assertTrue(valid_story(story, state), (story, state))
                report(stage="memory.desktop", story=story, private_bytes=results[story],
                       private_mib=round(results[story] / 2**20, 2), processes=breakdown.get(story), **state)
            if not retry:
                return
            stories = retry
        self.fail(f"Invalid viewport or canvas dimensions for {stories}")

    def measure(self, src, app, stories):
        from merlin_e2e import background_library, E2E_BUNDLE_ID

        binary = app / "Contents/MacOS/Merlin"
        with tempfile.TemporaryDirectory(prefix="merlin-tm-", dir="/tmp") as directory:
            root = Path(directory).resolve()
            config = {"app": str(app), "domain": E2E_BUNDLE_ID, "attach": attach_view_requested(), "env": {
                "XDG_CONFIG_HOME": str(root / "config"),
                "XDG_DATA_HOME": str(root / "data"),
                "MERLIN_WEBKIT_TEST_FOLDER": str(root / "webkit"),
                "DYLD_INSERT_LIBRARIES": str(background_library(root)),
            }}
            config["checks"] = str(root / "checks.jsonl")
            env = dict(os.environ, MERLIN_TELEMETRY_LAUNCH=json.dumps(config))
            env.pop("PYTHONPATH", None)
            self.addCleanup(subprocess.run, ["defaults", "delete", E2E_BUNDLE_ID], capture_output=True)
            subprocess.run(["defaults", "delete", E2E_BUNDLE_ID], capture_output=True)
            for key in ("showBookmarks", "newTabPopup"):
                subprocess.run(["defaults", "write", E2E_BUNDLE_ID, f"MerlinShell.{key}", "-string", "off"], check=True)

            # Use vpython from src to pick up the same packages as run_benchmark.
            # The selected stories use only the local server. Skip WPR downloads.
            command = [
                "vpython3", "-c", "import runpy,sys; runpy.run_path(sys.argv.pop(1),run_name='__main__')",
                str(Path(__file__).resolve()), "run", "memory.desktop", "--browser=exact",
                f"--browser-executable={binary}", "--profile-type=clean", "--compatibility-mode=no-field-trials",
                "--use-live-sites", "--output-format=csv", f"--output-dir={root / 'out'}",
                "--story-filter=^(" + "|".join(stories) + ")$", "--pageset-repeat=1", "--max-failures=1",
                "--extra-browser-args=--no-first-run --no-default-browser-check --use-mock-keychain "
                "--password-store=basic --window-size=1280,900 --merlin-test-shell-api "
                f"--modal-browser-socket={root}/s.sock --disable-backgrounding-occluded-windows",
            ]
            subprocess.run(command, cwd=src, env=env, check=True, timeout=1600)

            results, breakdown = {}, {}
            with (root / "out/results.csv").open(newline="") as stream:
                for row in csv.DictReader(stream):
                    name = row["name"].split(":")
                    if (len(name) == 5 and name[:2] == ["memory", "chrome"] and
                            name[3:] == ["reported_by_os", "private_footprint_size"] and name[2] != "all_processes"):
                        self.assertEqual((row["count"], row["unit"]), ("1", "B"))
                        breakdown.setdefault(row["stories"], {})[name[2]] = round(float(row["avg"]) / 2**20, 2)
                    if row["name"] != "memory:chrome:all_processes:reported_by_os:private_footprint_size":
                        continue
                    self.assertEqual((row["count"], row["unit"]), ("1", "B"))
                    self.assertNotIn(row["stories"], results)
                    results[row["stories"]] = int(float(row["avg"]))
            self.assertCountEqual(results.keys(), stories)
            states = {}
            for line in Path(config["checks"]).read_text().splitlines():
                state = json.loads(line)
                page = state.pop("page")
                self.assertNotIn(page, states)
                states[page] = state
            return results, breakdown, states


if __name__ == "__main__":
    run_telemetry()
