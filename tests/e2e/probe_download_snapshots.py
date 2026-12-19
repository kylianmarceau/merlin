"""Benchmark window snapshots with a large completed download history.

MERLIN_E2E_DOMAIN_SUFFIX=downloads scripts/run_e2e_tests.sh probe_download_snapshots

Set MERLIN_APP to compare builds. The runner prints the bundle's commit and
binary UUIDs. The probe measures the browser's user + system CPU time and
round-trip latency over the local shell bridge for both the Library's first
page and recent snapshots, then verifies cache invalidation and times
pause/resume updates of a live download against that same history.
"""
from __future__ import annotations

import json
import math
import os
import sqlite3
import statistics
import time
import uuid

from merlin_e2e import MerlinTestCase


class DownloadSnapshots(MerlinTestCase):
    def test_large_history(self):
        m = self.browser
        count = int(os.environ.get("MERLIN_PROBE_DOWNLOADS", "5000"))
        samples = int(os.environ.get("MERLIN_PROBE_SNAPSHOTS", "300"))
        self.assertGreaterEqual(count, 12)
        self.assertGreaterEqual(samples, 1)

        fixture, url = self.server.paced_download("fixture.txt")
        self.addCleanup(fixture.drop)
        fixture.allow()
        m.browserctl("open", url=url, where="current")
        self.wait(lambda: any(d["status"] == "done" for d in m.snapshot()["downloads"]),
                  "fixture download to complete")

        def fill():
            # Copy Chromium's own completed record so newly added columns and
            # their types are preserved. Only this run's profile is modified.
            with sqlite3.connect(m.profile / "Default" / "History") as db:
                db.row_factory = sqlite3.Row
                record = dict(db.execute("SELECT * FROM downloads").fetchone())
                columns = tuple(record)
                insert = f"INSERT INTO downloads ({','.join(columns)}) VALUES ({','.join('?' for _ in columns)})"
                for n in range(1, count):
                    row = record.copy()
                    name = f"fixture-{n}.txt"
                    path = str(m.downloads / name)
                    row.update(id=record["id"] + n, guid=str(uuid.uuid4()), current_path=path,
                               target_path=path, start_time=record["start_time"] + n,
                               end_time=record["end_time"] + n)
                    db.execute(insert, [row[c] for c in columns])
                    db.execute("INSERT INTO downloads_url_chains(id,chain_index,url) VALUES (?,0,?)",
                               (row["id"], self.server.url("/" + name)))

        m.restart(after_quit=fill)
        recent = self.wait(lambda: (d := m.snapshot()["downloads"]) and len(d) == 10
                           and d[0]["name"] == f"fixture-{count-1}.txt" and d,
                           "recent downloads to be restored in order", timeout=60)
        for _ in range(10):
            m.snapshot()

        def cpu():
            result = m.cdp.call("SystemInfo.getProcessInfo")
            return next(p["cpuTime"] for p in result["processInfo"] if p["type"] == "browser")

        # 100 visible records and one lookahead. Older builds ignore pageSize
        # and send the entire history. Keep that cost visible for comparisons.
        page = {"pageSize": 101, "query": ""}
        first = m.shell_call("downloads.list", page)["result"]
        rows = len(first)
        self.assertIn(rows, (min(101, count), count))
        self.assertEqual([r["id"] for r in first[:10]], [r["id"] for r in recent])
        payload = len(json.dumps(first, ensure_ascii=False, separators=(",", ":")).encode())
        page_times = []
        before = cpu()
        for _ in range(min(20, samples)):
            start = time.perf_counter_ns()
            result = m.shell_call("downloads.list", page)["result"]
            page_times.append((time.perf_counter_ns() - start) / 1e6)
            self.assertEqual(len(result), rows)
        browser_ms = (cpu() - before) * 1000 / len(page_times)
        print(json.dumps({"library": "downloads.list", "total": count, "returned": rows,
                          "compact_json_bytes": payload, "samples_ms": page_times,
                          "median_ms": round(statistics.median(page_times), 3),
                          "browser_cpu_ms_per_request": round(browser_ms, 3)}), flush=True)

        latencies = []
        before = cpu()
        for _ in range(samples):
            start = time.perf_counter_ns()
            result = m.snapshot()
            latencies.append((time.perf_counter_ns() - start) / 1e6)
            self.assertEqual([r["id"] for r in result["downloads"]], [r["id"] for r in recent])
        browser_ms = (cpu() - before) * 1000 / samples
        print(json.dumps({"rows": count, "samples": samples,
                          "median_ms": round(statistics.median(latencies), 3),
                          "p95_ms": round(sorted(latencies)[math.ceil(samples * .95) - 1], 3),
                          "browser_cpu_ms_per_snapshot": round(browser_ms, 3)}), flush=True)

        reply = m.shell_call("downloads.act", {"downloadId": recent[0]["id"], "action": "forget"})
        self.assertTrue(reply.get("ok"), reply)
        self.wait(lambda: [d["name"] for d in m.snapshot()["downloads"]] ==
                  [f"fixture-{n}.txt" for n in range(count-2, count-12, -1)],
                  "removing the newest download to expose the next item")

        paced, paced_url = self.server.paced_download("active.bin")
        self.addCleanup(paced.drop)
        m.browserctl("open", url=paced_url, where="current")
        active = self.wait(lambda: next((row for row in m.snapshot()["downloads"]
                                        if row["name"] == "active.bin" and row["status"] == "progress"
                                        and row["received"] >= 64 * 1024), None), "active download")
        expected = ["active.bin"] + [f"fixture-{n}.txt" for n in range(count-2, count-11, -1)]

        def toggle(paused):
            reply = m.shell_call("downloads.act", {"downloadId": active["id"], "action": "pause"})
            self.assertTrue(reply.get("ok"), reply)
            state = "paused" if paused else "progress"
            rows = m.snapshot()["downloads"]
            if not rows or rows[0]["status"] != state:
                rows = self.wait(lambda: (d := m.snapshot()["downloads"]) and d[0]["status"] == state and d,
                                 f"download {state}")
            self.assertEqual([x["name"] for x in rows], expected)

        for i in range(10):
            toggle(i % 2 == 0)
        latencies = []
        before = cpu()
        for i in range(samples):
            start = time.perf_counter_ns()
            toggle(i % 2 == 0)
            latencies.append((time.perf_counter_ns() - start) / 1e6)
        browser_ms = (cpu() - before) * 1000 / samples
        print(json.dumps({"active": "pause/resume + snapshot", "rows": count, "samples": samples,
                          "median_ms": round(statistics.median(latencies), 3),
                          "p95_ms": round(sorted(latencies)[math.ceil(samples * .95) - 1], 3),
                          "browser_cpu_ms_per_update": round(browser_ms, 3)}), flush=True)
        if samples % 2:
            toggle(False)
        paced.allow()
        self.wait(lambda: (d := m.snapshot()["downloads"]) and d[0]["name"] == "active.bin"
                  and d[0]["status"] == "done", "download finished")
