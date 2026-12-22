"""Time a key press at the page to the command field taking keys, and a key
to showing in it (plan, section 9: key press to field focused and typing).

MERLIN_APP=<Merlin.app> scripts/run_e2e_tests.sh probe_keys

background_app.m's `latency` sends ':' to the window as AppKit delivers a
key, waits for a field the shell draws to have the keyboard, sends 'x' and
waits for it to show in the field, timing both on the main thread. The same
code drives the React and the GPUI shell. Prints the medians and p95s of
RUNS presses. On GPUI it also times each Tab press to the selected card
in the accessibility tree while Control stays down.
"""
from __future__ import annotations

import json
import shutil
import statistics
import tempfile
import time
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

RUNS = 20


def summary(values: list[float]) -> dict:
    ordered = sorted(values)
    return {"median": round(statistics.median(ordered), 2),
            "p95": round(ordered[min(len(ordered) - 1, int(len(ordered) * 0.95))], 2)}


class KeyLatency(MerlinTestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences)
        except BaseException:
            cls.server.close()
            shutil.rmtree(cls.pointer_dir, ignore_errors=True)
            raise

    @classmethod
    def tearDownClass(cls) -> None:
        super().tearDownClass()
        shutil.rmtree(cls.pointer_dir, ignore_errors=True)

    def pointer(self, command: str) -> str:
        result = Path(str(self.pointer_file) + ".result")
        result.unlink(missing_ok=True)
        self.pointer_file.write_text(command)
        wait_until(result.exists, timeout=15, message=f"the window to answer {command!r}")
        return result.read_text()

    def mode(self) -> str:
        return self.browser.snapshot()["modal"]["mode"]

    def wait_for_page_input(self) -> None:
        # A document can finish loading while Start still covers it. In
        # that interval the Start field would accept the test's 'x' before
        # the page could even respond to ':'. Wait outside the timed region.
        def painted() -> bool:
            snapshot = self.browser.snapshot()
            return any(tab["id"] == snapshot["activeTabId"] and not tab.get("start")
                       for tab in snapshot["tabs"])

        self.wait(painted, "the page to replace Start")
        self.wait(lambda: self.pointer("shell-field") == "none", "Start to release the keyboard")

    def test_key_to_field(self) -> None:
        m = self.browser
        m.open("/page")
        self.wait_for_page_input()
        focus, typing = [], []
        for _ in range(RUNS):
            answer = self.pointer("latency")
            self.assertNotIn("no", answer, f"the command field never took the key (palette: {m.snapshot()['modal'].get('palette')})")
            a, b = (float(v) for v in answer.split())
            focus.append(a)
            typing.append(b)
            self.wait(lambda: self.mode() == "Normal", "the command field to close")
            time.sleep(0.3)

        print("\n" + json.dumps({"runs": RUNS, "key_to_field_ms": summary(focus), "key_to_text_ms": summary(typing)}))

    def test_tab_to_highlight(self) -> None:
        if self.pointer("unlabelled") == "unknown":
            self.skipTest("the tab preview probe needs GPUI")
        self.browser.open("/icon-page?name=Alpha")
        for title in ("Beta", "Gamma", "Delta"):
            self.browser.browserctl("open", url=self.server.url(f"/icon-page?name={title}"), where="tab")
            self.wait(lambda: self.browser.active_tab()["title"] == title, f"{title} to open")
        self.addCleanup(self.pointer, "shortcut escape ctrl-up")
        self.pointer("shortcut ctrl-down")
        timings = []
        for i in range(RUNS):
            title = ("Gamma", "Beta", "Alpha", "Delta")[i % 4]
            answer = self.pointer(f"tab-latency {title}")
            self.assertNotEqual(answer, "no highlight", f"missed {title} on Tab press {i + 1}")
            timings.append(float(answer))
        print("\n" + json.dumps({"runs": RUNS, "first_preview_ms": timings[0], "tab_to_highlight_ms": summary(timings[1:])}))
