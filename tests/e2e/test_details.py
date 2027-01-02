"""Small touches in the shell: drags, link drops, previews, splits and the player."""

from __future__ import annotations

import time
import unittest

from test_shortcuts import WindowKeysCase

# A minute of a very quiet, very low tone, long enough to be a media session.
TRACK = """(async () => {
  document.title = 'nightradio';
  const rate = 8000, n = rate * 60, b = new DataView(new ArrayBuffer(44 + n * 2));
  const text = (o, t) => [...t].forEach((c, i) => b.setUint8(o + i, c.charCodeAt(0)));
  text(0, 'RIFF'); b.setUint32(4, 36 + n * 2, true); text(8, 'WAVEfmt ');
  b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true);
  b.setUint32(24, rate, true); b.setUint32(28, rate * 2, true);
  b.setUint16(32, 2, true); b.setUint16(34, 16, true);
  text(36, 'data'); b.setUint32(40, n * 2, true);
  for (let i = 0; i < n; i++) b.setInt16(44 + i * 2, 300 * Math.sin(i * 2 * Math.PI * 30 / rate), true);
  const track = new Audio(URL.createObjectURL(new Blob([b], { type: 'audio/wav' })));
  document.body.append(track);
  await track.play();
  navigator.mediaSession.metadata = new MediaMetadata({ title: 'Slow tides', artist: 'Night Radio' });
  window.did = [];
  for (const a of ['play', 'pause', 'nexttrack'])
    navigator.mediaSession.setActionHandler(a, () => {
      did.push(a);
      if (a === 'pause') track.pause();
      if (a === 'play') track.play();
    });
  return 'ok';
})()"""


class DetailsCase(WindowKeysCase):
    def frame(self, label: str) -> tuple[float, float, float, float]:
        frame = self.wait(lambda: (f := self.pointer(f"find {label}")) != "none" and f, f"{label} to appear")
        x, y, width, height = map(float, frame.split())
        return x, y, width, height

    def middle(self, label: str) -> tuple[float, float]:
        x, y, width, height = self.frame(label)
        return x + width / 2, y + height / 2

    def titles(self) -> list[str]:
        return [tab["title"] for tab in self.browser.tabs()]

    def lay_out(self, *names: str) -> None:
        self.browser.open(f"/icon-page?name={names[0]}")
        for name in names[1:]:
            url = self.server.url(f"/icon-page?name={name}")
            self.assertTrue(self.browser.browserctl("open", url=url, where="background")["ok"])
        self.wait(lambda: self.titles() == list(names), "the tabs")

    def page_session(self, url: str) -> str:
        target = self.wait(lambda: next((t for t in self.browser.cdp.targets() if t["url"] == url), None), url)
        return self.browser.cdp.session_for(target["targetId"])


class TabRowTest(DetailsCase):
    def test_escape_puts_a_dragged_tab_back(self) -> None:
        self.lay_out("Alpha", "Beta", "Gamma", "Delta")
        x, y = self.middle("Beta")
        self.pointer(f"drag {x} {y} {x + 4} {y + 90} 900")
        time.sleep(0.4)
        self.pointer("shortcut escape")
        time.sleep(1)  # past the drag's own mouse-up
        self.assertEqual(self.titles(), ["Alpha", "Beta", "Gamma", "Delta"])
        # Without Escape, the same drag moves it.
        self.pointer(f"drag {x} {y} {x + 4} {y + 90}")
        self.wait(lambda: self.titles() != ["Alpha", "Beta", "Gamma", "Delta"], "the drag to move the tab")

    def test_a_dropped_link_opens_behind_the_page_as_the_last_tab(self) -> None:
        self.lay_out("Alpha", "Beta", "Gamma")
        x, y = self.middle("Beta")
        self.pointer(f"droplink {x} {y} 200 {self.server.url('/icon-page?name=Dropped')}")
        self.wait(lambda: self.titles() == ["Alpha", "Beta", "Gamma", "Dropped"], "the link's tab at the end")
        self.assertEqual(self.browser.active_tab()["title"], "Alpha")

    def test_a_link_dragged_away_opens_nothing(self) -> None:
        self.lay_out("Alpha", "Beta")
        x, y = self.middle("Beta")
        self.pointer(f"droplink {x} {y} 200 {self.server.url('/icon-page?name=Dropped')} leave")
        time.sleep(0.8)
        self.assertEqual(self.titles(), ["Alpha", "Beta"])


class PreviewTest(DetailsCase):
    def peeked(self, url: str) -> bool:
        return any(t["type"] == "other" and t["url"] == url for t in self.browser.cdp.targets())

    def test_previews_open_with_the_keyboard_and_close_time_after_time(self) -> None:
        self.browser.open("/page")
        doc = self.server.url("/doc")
        for _ in range(3):
            self.browser.command(f"peek {doc}")
            self.wait(lambda: self.peeked(doc), "the preview")
            session = self.page_session(doc)
            self.wait(lambda: self.browser.eval("document.hasFocus()", session), "the preview to have the keyboard")
            self.pointer("shortcut escape")
            self.wait(lambda: not self.peeked(doc), "Escape to close the preview")
        self.assertEqual(len(self.browser.tabs()), 1)


class SplitTest(DetailsCase):
    def test_a_click_in_a_side_makes_it_the_active_one(self) -> None:
        self.browser.open("/page")
        self.browser.command(f"vsplit {self.server.url('/doc')}")
        self.wait(lambda: len(self.browser.tabs()) == 2 and self.browser.tabs()[1]["active"], "the split")
        # The test's window is never the active one, and pages take clicks in
        # such a window only while DevTools is attached to them.
        for path in ("/page", "/doc"):
            self.page_session(self.server.url(path))
        time.sleep(0.6)  # the sides slide into place
        for side, x in ((0, 400), (1, 1000), (0, 400), (1, 1000)):
            self.pointer(f"pageclick {x} 600")
            self.wait(lambda: self.browser.tabs()[side]["active"], f"side {side} to be active")

    def test_the_divider_moves_and_ends_the_split(self) -> None:
        self.browser.open("/page")
        self.browser.command(f"vsplit {self.server.url('/doc')}")
        self.wait(lambda: len(self.browser.tabs()) == 2 and self.drawn("Divider"), "the split")
        left, right = (self.page_session(self.server.url(path)) for path in ("/page", "/doc"))
        width = lambda session: self.browser.eval("innerWidth", session)
        time.sleep(0.6)  # the sides slide into place
        self.wait(lambda: abs(width(left) - width(right)) <= 2, "two halves")
        whole = width(left) + width(right)
        x, y = self.middle("Divider")
        # A third is one of the places that hold it.
        self.pointer(f"dragwait {x} {y} {x - whole / 6 + 5} {y}")
        self.wait(lambda: abs(width(left) - whole / 3) <= 2, "the left page to have a third")
        self.assertAlmostEqual(width(left) + width(right), whole, delta=2)
        # A step is a twentieth, for VoiceOver as for the arrow keys.
        self.pointer("increment Divider")
        self.wait(lambda: abs(width(left) - whole * (1 / 3 + 0.05)) <= whole * 0.03, "the left page to grow by a step")
        # Let go close to the edge, the other page has the window.
        x, y = self.middle("Divider")
        self.pointer(f"dragwait {x} {y} {x - width(left) + 40} {y}")
        self.wait(lambda: not self.drawn("Divider"), "the split to end")
        self.wait(lambda: abs(width(right) - whole) <= 20, "the page that stays to take the room")
        self.assertEqual(len(self.browser.tabs()), 2, "its tab stays")


class PlayerTest(DetailsCase):
    extra_args = ["--autoplay-policy=no-user-gesture-required", "--mute-audio"]

    def test_the_player_mutes_a_tab_and_can_still_unmute_it(self) -> None:
        self.browser.open("/page")
        self.assertEqual(self.browser.eval(TRACK), "ok")
        session = self.page_session(self.server.url("/page"))
        self.browser.command("tabnew " + self.server.url("/doc"))
        x, y, _, height = self.frame("Pause")
        self.pointer(f"move {x - 60} {y + height / 2}")
        self.click("Next track")
        self.wait(lambda: self.browser.eval("did.join()", session) == "nexttrack", "the page to skip")
        tab = lambda: next(t for t in self.browser.snapshot()["tabs"] if t["title"] == "nightradio")
        muted = self.frame("Mute nightradio")
        self.click("Mute nightradio")
        self.wait(lambda: tab()["muted"], "the tab to be muted")
        self.assertEqual(self.frame("Unmute nightradio"), muted, "the button stays under the pointer")
        self.assertTrue(self.drawn("Slow tides, Night Radio, muted in nightradio. Go to tab"), "it keeps its name")
        self.click("Unmute nightradio")
        self.wait(lambda: not tab()["muted"], "the tab to be heard again")
        self.click("Pause")
        self.wait(lambda: self.browser.eval("did.join()", session) == "nexttrack,pause", "the page to pause")


class SettingsTest(DetailsCase):
    def reveal(self, setting: str, control: str) -> None:
        """Opens Settings at `setting`, in General, and waits for its row to rest in view."""
        if not self.drawn("Close Settings"):
            self.pointer("key cmd-,")
        self.click("Search Settings")
        self.pointer(f"type {setting.lower()}")
        self.wait(lambda: self.drawn(f"{setting}, in General"), "the setting to be found")
        self.pointer("key return")
        top = self.frame("Close Settings")[1]
        places = [0.0, 1.0]

        def rests() -> bool:
            places.append(self.frame(control)[1])
            return places[-1] == places[-2] and top + 40 < places[-1] < top + 420

        self.wait(rests, f"{setting} to rest in view")

    def test_a_pop_up_takes_a_choice_by_click_and_by_keys(self) -> None:
        setting = "Peek at a link with"
        self.reveal(setting, f"{setting}: Off")
        self.click(f"{setting}: Off")
        self.click("Shift-click")
        self.wait(lambda: self.drawn(f"{setting}: Shift-click"), "the choice that was clicked")
        self.wait(lambda: not self.drawn("Option-click"), "its list to fold back")
        # The list opens at the choice there is.
        self.click(f"{setting}: Shift-click")
        self.wait(lambda: self.drawn("Option-click"), "the list")
        self.pointer("key down")
        self.pointer("key return")
        self.wait(lambda: self.drawn(f"{setting}: Option-click"), "the choice below it")
        # Escape leaves the choice, and Settings, as they were.
        self.click(f"{setting}: Option-click")
        self.wait(lambda: self.drawn("Shift-click"), "the list")
        self.pointer("key up")
        self.pointer("key escape")
        self.wait(lambda: not self.drawn("Shift-click"), "the list to close")
        self.assertTrue(self.drawn(f"{setting}: Option-click"))

    def test_a_shortcut_is_recorded_as_it_is_pressed(self) -> None:
        self.reveal("Open a compact window from any app", "Record Shortcut")
        self.click("Record Shortcut")
        self.wait(lambda: self.drawn("Type a shortcut"), "it to listen")
        self.pointer("press shift 0")
        self.wait(lambda: "Hold two of" in self.pointer("texts"), "what a shortcut needs")
        self.assertTrue(self.drawn("Type a shortcut"), "it goes on listening")
        # F20 with everything held: no app on this Mac loses a key of its own.
        self.pointer("press ctrl-alt-shift-cmd 90")
        self.wait(lambda: self.drawn("⌃⌥⇧⌘F20"), "the shortcut")
        self.click("Remove the Shortcut")
        self.wait(lambda: self.drawn("Record Shortcut"), "it to be forgotten")
        # Escape ends it without one.
        self.click("Record Shortcut")
        self.wait(lambda: self.drawn("Type a shortcut"), "it to listen again")
        self.pointer("press none 53")
        self.wait(lambda: self.drawn("Record Shortcut"), "it to stop")
        self.assertTrue(self.drawn("Close Settings"), "Settings stay open")


if __name__ == "__main__":
    unittest.main()
