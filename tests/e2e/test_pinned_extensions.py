"""Extensions pinned beside the Extensions button: a pin puts its icon there,
one click opens it and the next closes it, and a drag puts them in order.

Two copies of fixtures/extension under names of their own are loaded with
--load-extension, as in test_extensions.
"""

from __future__ import annotations

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from test_shortcuts import WindowKeysCase

EXTENSION = Path(__file__).resolve().parent / "fixtures" / "extension"
FIRST, SECOND = "First Extension", "Second Extension"


class PinnedExtensionsTest(WindowKeysCase):
    @classmethod
    def setUpClass(cls) -> None:
        # Away from the checkout, which may be in a folder macOS asks about.
        directory = tempfile.TemporaryDirectory(prefix="merlin-e2e-pins-")
        cls.addClassCleanup(directory.cleanup)
        copies = []
        for name in (FIRST, SECOND):
            copy = Path(directory.name) / name.split()[0].lower()
            shutil.copytree(EXTENSION, copy)
            manifest = json.loads((copy / "manifest.json").read_text())
            manifest["name"] = manifest["action"]["default_title"] = name
            (copy / "manifest.json").write_text(json.dumps(manifest))
            copies.append(str(copy))
        cls.extra_args = [f"--load-extension={','.join(copies)}",
                          # Chromium otherwise ignores --load-extension in branded builds.
                          "--disable-features=DisableLoadExtensionCommandLineSwitch"]
        super().setUpClass()

    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/page")
        self.addCleanup(self.unpin_all)

    def unpin_all(self) -> None:
        for extension in self.browser.snapshot().get("extensions") or []:
            self.browser.shell_call("extensions.pin", {"id": extension["id"], "pinned": False})
        self.wait(lambda: self.pins() == [], "the pins to go")

    def pins(self) -> list[str]:
        return [e["name"] for e in self.browser.snapshot().get("extensions") or []]

    def frame(self, label: str) -> list[float]:
        answer = self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, f"{label} to appear")
        return [float(v) for v in answer.split()]

    def pin(self, *names: str) -> None:
        self.click("Extensions")
        for name in names:
            self.click(f"Pin {name}")
            self.wait(lambda: name in self.pins(), f"{name} to be pinned")
            self.wait(lambda: self.drawn(f"Unpin {name}"), "its button to say so")
        self.click("Extensions")
        self.wait(lambda: not self.drawn(f"Unpin {names[0]}"), "the list to close")

    def test_one_click_opens_it_and_the_next_closes_it(self) -> None:
        self.assertFalse(self.drawn(FIRST))
        self.pin(FIRST)
        x, _, w, _ = self.frame(FIRST)
        self.assertLessEqual(x + w, self.frame("Extensions")[0] + 1, "it belongs left of the Extensions button")
        self.click(FIRST)
        popup = self.wait(lambda: self.browser.snapshot().get("extensionPopup"), "its page to open")
        self.assertEqual(popup["name"], FIRST)
        self.assertFalse(self.drawn(f"Unpin {FIRST}"), "the list isn't needed")
        self.pointer(f"click {x + w / 2} {self.frame('Extensions')[1] + w / 2}")
        self.wait(lambda: not self.browser.snapshot().get("extensionPopup"), "the next click to close it")

    def test_a_drag_puts_them_in_order(self) -> None:
        self.pin(FIRST, SECOND)
        self.assertEqual(self.pins(), [FIRST, SECOND])
        x, y, w, h = self.frame(FIRST)
        to = self.frame(SECOND)
        self.pointer(f"dragwait {x + w / 2} {y + h / 2} {to[0] + to[2] / 2 + 4} {y + h / 2}")
        self.wait(lambda: self.pins() == [SECOND, FIRST], "the new order to be kept")
        self.wait(lambda: self.frame(SECOND)[0] < self.frame(FIRST)[0], "the icons to change places")
        self.assertFalse(self.browser.snapshot().get("extensionPopup"), "a drag isn't a click")

    def test_unpinning_takes_it_away(self) -> None:
        self.pin(FIRST)
        self.click("Extensions")
        self.click(f"Unpin {FIRST}")
        self.wait(lambda: self.pins() == [], "it to be unpinned")
        self.wait(lambda: self.drawn(f"Pin {FIRST}"), "its button to offer a pin again")
        self.click("Extensions")
        self.wait(lambda: not self.drawn(FIRST), "its icon to leave")


if __name__ == "__main__":
    unittest.main()
