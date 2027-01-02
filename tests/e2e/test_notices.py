"""What Merlin says by itself: that it has been updated, and that ⌘Q is to be held."""

from __future__ import annotations

import plistlib
import subprocess
import time
import unittest

from merlin_e2e import find_app
from test_shortcuts import WindowKeysCase


class UpdatedTest(WindowKeysCase):
    shell_preferences = {"lastVersion": "0.0.1"}

    def test_the_first_start_after_an_update_says_so_once(self) -> None:
        with (find_app() / "Contents/Info.plist").open("rb") as info:
            version = plistlib.load(info).get("MerlinVersion")
        if not version:
            self.skipTest("only a packaged app has a version to be updated to")
        words = f"Merlin {version} is here"
        self.assertFalse(self.drawn(words), "nobody looks yet")
        self.pointer("front")
        self.wait(lambda: self.drawn(words), "the note")
        self.assertTrue(self.drawn("What’s New"))
        time.sleep(0.6)  # it has risen to its place
        x, y, w, h = map(float, self.pointer(f"find {words}").split())
        self.pointer(f"move {x + w / 2} {y + h / 2}")
        time.sleep(7)  # longer than a note stays by itself
        self.assertTrue(self.drawn(words), "it waits for as long as it is pointed at")
        self.click("Dismiss")
        self.wait(lambda: not self.drawn(words), "the note to go")
        self.browser.restart()
        self.wait(lambda: self.drawn("New tab"), "the window")
        self.pointer("front")
        time.sleep(2)  # longer than the note takes to come
        self.assertFalse(self.drawn(words), "it has been said")


class QuitTest(WindowKeysCase):
    shell_preferences = {"warnBeforeQuitting": "on"}

    def running(self) -> bool:
        return subprocess.run(["pgrep", "-f", "--", f"--user-data-dir={self.browser.profile}"],
                              capture_output=True).returncode == 0

    def test_command_q_has_to_be_held(self) -> None:
        self.pointer("hold q 250")
        self.wait(lambda: self.drawn("Keep holding to quit"), "what to do while it is held")
        self.wait(lambda: self.drawn("Hold ⌘Q to quit"), "what to do once it is let go")
        self.wait(lambda: not self.drawn("Hold ⌘Q to quit"), "it to leave again")
        self.assertTrue(self.running())
        # Held until the pill is full, it quits.
        self.doCleanups()  # they ask the window for something
        self.pointer("hold q 5000")
        self.wait(lambda: not self.running(), "Merlin to quit")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
