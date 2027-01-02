"""Download actions, as the shell's download rows and menus send them (M02).

Every action goes through shell_call("downloads.act"), the bridge call the
shell's buttons make, on a download the fixture server paces
(PacedDownload), so each state is held until the test moves on.

Opening a file and showing it in Finder put windows in front of whoever is
using the Mac, so those two only run with MERLIN_E2E_DESKTOP=1; the rest of
the time their refusals still prove the shell's names reach them.
"""

from __future__ import annotations

import os
import shutil
import tempfile
import time
import unittest
from pathlib import Path
from typing import Optional

from merlin_e2e import Merlin, MerlinTestCase, PacedDownload, PageServer, wait_until


class DownloadsTest(MerlinTestCase):
    def act(self, row: dict, action: str) -> dict:
        return self.browser.shell_call("downloads.act", {"downloadId": row["id"], "action": action})

    def ok(self, row: dict, action: str) -> None:
        reply = self.act(row, action)
        self.assertTrue(reply.get("ok"), f"{action}: {reply}")

    def refused(self, row: dict, action: str, error: str) -> None:
        self.assertEqual(self.act(row, action), {"v": 1, "id": 1, "ok": False, "error": error}, action)

    def row(self, name: str) -> Optional[dict]:
        reply = self.browser.shell_call("downloads.list")
        self.assertTrue(reply.get("ok"), reply)
        return next((d for d in reply["result"] if d["name"] == name), None)

    def status(self, name: str, status: str, timeout: float = 20) -> dict:
        def reached():
            row = self.row(name)
            return row if row and row.get("status") == status else None
        return self.wait(reached, f"{name} to be {status}", timeout=timeout)

    def start(self, name: str) -> tuple[PacedDownload, dict]:
        """Starts a paced download and returns it once its first bytes arrived."""
        download, url = self.server.paced_download(name)
        self.addCleanup(download.drop)  # never leave a server thread waiting
        self.browser.browserctl("open", url=url, where="current")
        row = self.wait(lambda: (r := self.row(name)) and r.get("status") == "progress" and
                        r["received"] >= 64 * 1024 and r, f"{name} to start")
        return download, row

    def file(self, name: str):
        return self.browser.downloads / name

    def test_library_pages_skip_newer_items_and_filter_before_the_limit(self):
        def finish(name):
            download, row = self.start(name)
            download.allow()
            self.status(name, "done")
            return row["id"]

        def page(**args):
            reply = self.browser.shell_call("downloads.list", {"pageSize": 1, **args})
            self.assertTrue(reply.get("ok"), reply)
            return [row["id"] for row in reply["result"]]

        oldest = finish("library-notes.bin")
        finish("library-other.bin")
        newest = finish("library-notes-2.bin")
        self.assertEqual(page(query="LIBRARY-NOTES"), [newest])
        # A new item at the head must not shift a previously issued cursor.
        finish("library-notes-3.bin")
        self.assertEqual(page(query="library-notes", afterId=newest), [oldest])
        self.assertEqual(page(query="library-notes", afterId=oldest), [])
        self.assertEqual(page(afterId="invalid"), [])

    def test_pause_and_resume(self):
        download, row = self.start("paused.bin")
        self.ok(row, "pause")
        self.status("paused.bin", "paused")
        # The same action resumes it.
        self.ok(row, "pause")
        self.status("paused.bin", "progress")
        # The modal command runs the same action.
        self.browser.command(f"browser download-pause {row['id']}")
        self.status("paused.bin", "paused")
        self.browser.command(f"browser download-pause {row['id']}")
        self.status("paused.bin", "progress")
        download.allow()
        self.status("paused.bin", "done")
        self.assertEqual(self.file("paused.bin").read_bytes(), download.body)

    def test_cancel(self):
        _, row = self.start("cancelled.bin")
        self.ok(row, "cancel")
        self.status("cancelled.bin", "cancelled")
        self.assertFalse(self.file("cancelled.bin").exists())
        self.refused(row, "cancel", "The download is not running")
        self.refused(row, "show", "The file is no longer on disk")
        self.refused(row, "retry", "This download cannot be resumed")

    def test_retry_after_the_connection_drops(self):
        download, row = self.start("retried.bin")
        download.drop()
        # Chromium retries a lost connection a few times by itself, then
        # stops: wait until it has given up.
        self.status("retried.bin", "failed", timeout=30)
        def settled():
            before = len(download.requests)
            time.sleep(1)
            return len(download.requests) == before and self.row("retried.bin")["status"] == "failed"
        self.wait(settled, "Chromium to stop retrying by itself", timeout=30)
        self.assertFalse(self.file("retried.bin").exists())
        asked = len(download.requests)
        download.allow()
        self.ok(row, "retry")
        self.status("retried.bin", "done")
        self.assertGreater(len(download.requests), asked, "retry should fetch the file again")
        self.assertEqual(self.file("retried.bin").read_bytes(), download.body)

    def test_forget_a_finished_download(self):
        download, row = self.start("forgotten.bin")
        self.refused(row, "forget", "Cancel the download first")
        download.allow()
        self.status("forgotten.bin", "done")
        self.ok(row, "forget")
        self.wait(lambda: self.row("forgotten.bin") is None, "the download to leave the list")
        # Forgetting removes it from the list, not from the disk.
        self.assertTrue(self.file("forgotten.bin").is_file())

    def test_open_and_show_wait_for_the_file(self):
        download, row = self.start("pending.bin")
        self.refused(row, "open", "The file is not ready to open")
        self.refused(row, "discard", "Only held-back files are discarded")
        download.allow()
        self.status("pending.bin", "done")
        self.refused(row, "pause", "The download is not running")

    @unittest.skipUnless(os.environ.get("MERLIN_E2E_DESKTOP") == "1",
                         "opens a file and a Finder window; set MERLIN_E2E_DESKTOP=1")
    def test_open_and_show_a_finished_file(self):
        download, row = self.start("shown.txt")
        download.allow()
        self.status("shown.txt", "done")
        self.ok(row, "show")
        self.ok(row, "open")


class PointerCase(MerlinTestCase):
    """Finds and presses the shell's own controls."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.server = PageServer()
        cls.pointer_dir = Path(tempfile.mkdtemp(prefix="merlin-e2e-pointer-"))
        cls.pointer_file = cls.pointer_dir / "pointer"
        try:
            cls.browser = Merlin(cls.server, cls.extra_args, cls.shell_api, cls.local_state,
                                 extra_env={"MERLIN_E2E_POINTER": str(cls.pointer_file)},
                                 preferences=cls.preferences, shell_preferences=cls.shell_preferences)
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
        wait_until(result.exists, message=f"the window to answer {command!r}")
        return result.read_text()

    def frame(self, label: str) -> tuple[float, float, float, float]:
        def found() -> str | None:
            answer = self.pointer(f"find {label}")
            return None if answer == "none" else answer
        x, y, w, h = (float(v) for v in self.wait(found, f"{label!r} to be drawn").split())
        return x, y, w, h


class DownloadDragTest(PointerCase):
    """A finished file dragged out of the downloads popover, as to the desktop.

    The press and the drag go to the window's real views through
    background_app.m (MERLIN_E2E_POINTER); the drag that would leave the
    window is caught there, and its files read back with `dragged`.
    """

    row = DownloadsTest.row
    status = DownloadsTest.status
    start = DownloadsTest.start
    file = DownloadsTest.file

    def click(self, label: str) -> None:
        x, y, w, h = self.frame(label)
        self.pointer(f"click {x + w / 2} {y + h / 2}")

    def drag_out(self, label: str) -> str:
        """Drags the row labelled `label` up past the window's top edge; returns what macOS was handed."""
        places = [self.frame(label)]

        def rests() -> bool:
            places.append(self.frame(label))
            return len(places) > 3 and len(set(places[-4:])) == 1

        self.wait(rests, "the panel to have opened")
        x, y, w, h = places[-1]
        answer = self.pointer(f"drag {x + w / 2} {y + h / 2} {x + w / 2} -40")
        if answer == "unknown":
            self.skipTest("the harness drags only in the GPUI shell")
        time.sleep(0.6)  # the moves come a frame apart, after the answer
        return self.pointer("dragged")

    def test_a_finished_file_drags_out_of_the_window(self):
        download, _ = self.start("dragged.bin")
        download.allow()
        self.status("dragged.bin", "done")
        x, y, w, h = self.frame("Downloads")
        self.pointer(f"click {x + w / 2} {y + h / 2}")
        self.assertEqual(Path(self.drag_out("Open dragged.bin")).resolve(), self.file("dragged.bin").resolve())
        # A file that's gone from the disk has nothing to hand over.
        self.file("dragged.bin").unlink()
        self.assertEqual(self.drag_out("Open dragged.bin"), "none")

    def test_controls_with_a_long_filename(self):
        name = "invoice-" + "2026-" * 12 + "download.bin"
        download, _ = self.start(name)
        if self.pointer("find View all downloads") == "none":
            self.click("Downloads")
        self.frame("Pause")
        time.sleep(0.3)  # let the popover settle before measuring the controls
        x, y, w, h = self.frame("Pause")
        cx, cy, cw, ch = self.frame("Cancel")
        self.assertLessEqual(x + w, cx)
        self.assertAlmostEqual(y + h / 2, cy + ch / 2, delta=1)
        self.assertEqual((w, h), (cw, ch))
        self.click("Pause")
        self.status(name, "paused")
        self.click("Resume")
        self.status(name, "progress")
        download.allow()
        self.status(name, "done")
        self.frame("Open " + name)
        self.click("View all downloads")
        self.frame("Search downloads")
        self.frame("Open " + name)
        time.sleep(0.3)  # let the sheet's entrance finish
        self.click("Close Library")
        self.wait(lambda: self.pointer("find Search downloads") == "none", "the Library to close")

    def test_downloads_anchor_and_click_target_follow_tab_layout(self):
        for side in (True, False):
            self.browser.command(f"vertical-tabs {'on' if side else 'off'}")

            def moved():
                frame = self.pointer("find Downloads")
                if frame == "none":
                    return False
                x, y, w, h = map(float, frame.split())
                return (x < 500) == side

            self.wait(moved, "the downloads button to follow the tabs")
            x, y, w, h = self.frame("Downloads")
            # On top it is one of the two in the corner's pill.
            self.assertEqual((w, h), (28, 28) if side else (30, 24))
            if side:
                # Beside the Space's title, in line with it.
                title_x, title_y, title_w, title_h = self.frame("Space Home")
                self.assertGreaterEqual(x, title_x + title_w)
                self.assertAlmostEqual(y + h / 2, title_y + title_h / 2, delta=1)
            self.pointer(f"click {x + w / 2} {y + h / 2}")
            _, menu_y, _, _ = self.frame("View all downloads")
            self.assertGreater(menu_y, y + h)
            self.pointer(f"click {x + w / 2} {y + h / 2}")
            self.wait(lambda: self.pointer("find View all downloads") == "none", "the same button to dismiss downloads")


class SidebarHeaderTest(PointerCase):
    """The header's buttons, with the address in the toolbar."""

    shell_preferences = {"addressBar": "toolbar", "sidebarWidth": "252"}

    def test_more_joins_downloads_until_the_sidebar_is_too_narrow(self):
        self.browser.open("/page")
        title_x, title_y, title_w, title_h = self.frame("Space Home")
        x, y, w, h = self.frame("Downloads")
        more_x, more_y, more_w, _ = self.frame("More")
        self.assertGreaterEqual(x, title_x + title_w)
        self.assertEqual((more_x, more_y), (x + w + 2, y))
        # The tiles and tab rows below end at the same place.
        self.assertAlmostEqual(more_x + more_w, 252 - 9, delta=1)
        self.pointer(f"click {more_x + more_w / 2} {more_y + h / 2}")
        self.wait(lambda: "Settings" in self.pointer("menu"), "More's menu")

        # Narrowed to its least, the title keeps its room and More goes to the bottom.
        self.pointer("dragwait 252 400 120 400")
        self.wait(lambda: self.frame("More")[1] > 500, "More to move to the bottom row")
        x, y, w, _ = self.frame("Downloads")
        title_x, title_y, title_w, title_h = self.frame("Space Home")
        self.assertLess(y, 40)
        self.assertGreaterEqual(x, title_x + title_w)
        self.assertGreaterEqual(title_w, 48)


if __name__ == "__main__":
    unittest.main()
