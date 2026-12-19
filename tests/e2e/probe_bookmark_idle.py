"""Look for idle icon churn while holding the bookmark bar at 320 rows.

Run scripts/run_e2e_tests.sh probe_bookmark_idle on an isolated GPUI build.
This tests the discontinuity at the old 300-key boundary. The hidden harness
forces rendering, so these numbers are unsuitable for estimating battery life.
"""
import json
import statistics
import time
import uuid

from merlin_e2e import MerlinTestCase


class BookmarkIdle(MerlinTestCase):
    def seed(self, unique):
        roots = {}
        for folder_id, name in enumerate(("bookmark_bar", "other", "synced"), 1):
            children = []
            if name == "bookmark_bar":
                for i in range(320):
                    children.append({
                        "id": str(i + 10), "name": f"Audit{i:03}", "type": "url",
                        "url": self.server.url(f"/doc?n={i % unique}"), "guid": str(uuid.uuid4()),
                    })
            roots[name] = {"id": str(folder_id), "name": name, "type": "folder", "children": children}
        (self.browser.profile / "Default/Bookmarks").write_text(json.dumps({"version": 1, "roots": roots}))

    def test_idle_with_more_distinct_pages_than_cache_entries(self):
        m = self.browser

        def cpu_seconds():
            processes = m.cdp.call("SystemInfo.getProcessInfo")["processInfo"]
            return next(p["cpuTime"] for p in processes if p["type"] == "browser")

        controls, large = [], []
        for unique in (299, 301, 320, 299):
            m.restart(after_quit=lambda: self.seed(unique))
            m.reset()
            self.assertEqual(m.shell_call("bookmarks.folder")["result"]["items"][0]["count"], 320)
            time.sleep(2)
            m.press("t")

            def on_start_page():
                s = m.snapshot()
                return any(t.get("start") and t["id"] == s["activeTabId"] for t in s["tabs"])

            self.wait(on_start_page, "the New Tab page")
            time.sleep(4)
            for _ in range(2):
                start, before = time.monotonic(), cpu_seconds()
                time.sleep(4)
                percent = 100 * (cpu_seconds() - before) / (time.monotonic() - start)
                self.assertTrue(on_start_page())
                print(json.dumps({"marks": 320, "unique": unique, "browser_cpu": round(percent, 2)}), flush=True)
                (controls if unique == 299 else large).append(percent)
            self.assertTrue(m.browserctl("focus", tab=1)["ok"])

        # Allow unrelated startup noise, but reject a sustained redraw loop.
        self.assertLess(statistics.median(large), statistics.median(controls) + 10)
