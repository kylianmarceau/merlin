"""Measure blocker residency on one local page in a separate E2E preferences domain.

MERLIN_E2E_DOMAIN_SUFFIX=blocker scripts/run_e2e_tests.sh probe_blocker_residency

The probe warms the default lists before comparison. Each condition starts a new
process on the same temp profile. It reports physical footprints in MiB.
"""
from __future__ import annotations

import json
import statistics
import subprocess
import time

from merlin_e2e import MerlinTestCase, ROOT


class BlockerResidency(MerlinTestCase):
    def state(self):
        reply = self.browser.shell_call("settings.get")
        self.assertTrue(reply.get("ok"), reply)
        return reply["result"]["adblock"]

    def test_global_and_list_settings(self):
        m = self.browser
        probe = m.dir / "probe"
        subprocess.run(["xcrun", "clang", "-O2", str(ROOT / "scripts/final_bench/probe.c"),
                        "-o", str(probe)], check=True)
        groups = self.state()["groups"]
        self.assertTrue(groups)
        self.wait(lambda: self.state()["status"].startswith("Ad blocking ready"),
                  "bundled lists to be ready", timeout=45)
        # Reversed order in the second half helps expose drift between launches.
        conditions = [(True, groups), (False, groups), (True, [])]
        for enabled, lists in conditions + list(reversed(conditions)):
            def set_preferences():
                path = m.profile / "Default" / "Preferences"
                prefs = json.loads(path.read_text())
                blocker = prefs.setdefault("merlin", {}).setdefault("adblock", {})
                blocker.update(enabled=enabled, lists=lists, updates=False)
                path.write_text(json.dumps(prefs))

            m.restart(after_quit=set_preferences)
            m.open("/page")
            for tab in list(m.cdp.pages()):
                if tab["url"] != self.server.url("/page", "localhost"):
                    m.cdp.call("Target.closeTarget", {"targetId": tab["targetId"]})
            state = self.state()
            self.assertEqual(state["enabled"], enabled)
            self.assertEqual(state["groups"], lists)
            expected = "Ad blocking ready" if enabled and lists else "Ad blocking disabled"
            self.wait(lambda: self.state()["status"].startswith(expected), expected, timeout=45)
            time.sleep(6)
            processes = m.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
            pid = next(p["id"] for p in processes if p["type"] == "browser")
            browser, total, counts = [], [], []
            for sample in range(3):
                if sample:
                    time.sleep(1)
                data = json.loads(subprocess.check_output([str(probe), str(m.app), str(pid)]))["processes"]
                browser.append(next(p["footprint"] for p in data if p["pid"] == pid) / 2**20)
                total.append(sum(p["footprint"] for p in data) / 2**20)
                counts.append(len(data))
            print(json.dumps({"enabled": enabled, "groups": lists, "processes": counts,
                              "browser_MiB": round(statistics.median(browser), 2),
                              "total_MiB": round(statistics.median(total), 2)}), flush=True)
