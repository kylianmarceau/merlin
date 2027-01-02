"""Small touches in the shell: drags, link drops, previews, splits and the player."""

from __future__ import annotations

import json
import os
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

    def rest(self, place) -> None:
        """Waits until `place` is there and has stopped moving."""
        seen: list = []

        def still() -> bool:
            seen.append(place())
            time.sleep(0.1)
            return len(seen) > 4 and seen[-1] != "none" and all(one == seen[-1] for one in seen[-5:])

        self.wait(still, "it to come to rest")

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
        places = [0.0, 1.0]
        self.wait(lambda: places.append(self.middle("Divider")[0]) or places[-1] == places[-2], "the divider to rest")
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

    def test_a_track_is_wound_to_a_place_in_it(self) -> None:
        self.browser.open("/page")
        self.assertEqual(self.browser.eval(TRACK), "ok")
        shown = self.browser.snapshot()
        media = lambda: next(t.get("media") or {} for t in self.browser.snapshot()["tabs"] if t["id"] == shown["activeTabId"])
        self.wait(lambda: media().get("position"), "the page to say where the track is")
        self.assertEqual(round(media()["position"]["length"]), 60)
        self.assertTrue(self.browser.shell_call("tabs.seek", {"tabId": shown["activeTabId"], "seconds": 30})["ok"])
        self.wait(lambda: 30 <= self.browser.eval("document.querySelector('audio').currentTime") < 35, "the track to be there")
        self.wait(lambda: 30 <= media()["position"]["at"] < 35, "the player to hear of it")


class FindTest(DetailsCase):
    """The ring drawn round a match stands where the page comes to rest."""

    def setUp(self) -> None:
        super().setUp()
        self.browser.command("vertical-tabs off")
        words = "".join(f"<p style='margin:0 0 300px'>word {n} tulip</p>" for n in range(12))
        box = f"<div style='height:300px;overflow:auto;background:#eee'>{words}</div>"
        self.browser.open("/page")
        self.browser.eval(f"document.body.innerHTML = {json.dumps(words + box)}; document.activeElement.blur()")
        self.click("Page controls")
        self.rest(lambda: self.pointer("find Find in page"))
        self.click("Find in page")
        self.wait(lambda: self.found().get("visible"), "the find bar")
        self.pointer("type tulip")
        self.wait(lambda: self.found()["matches"] == 24 and self.found().get("place"), "the matches")

    def found(self) -> dict:
        return self.browser.snapshot().get("find") or {}

    def drawn_at(self, match: int) -> list[int]:
        """Where the page draws that match now."""
        return json.loads(self.browser.eval(f"""(() => {{
          const word = document.querySelectorAll('p')[{match - 1}].firstChild, range = document.createRange();
          range.setStart(word, word.length - 5); range.setEnd(word, word.length);
          const box = range.getBoundingClientRect();
          return JSON.stringify([Math.round(box.x), Math.round(box.y)]);
        }})()"""))

    def rests(self, match: int) -> None:
        self.wait(lambda: self.found()["ordinal"] == match and self.found().get("place"), f"match {match}")
        self.rest(lambda: self.drawn_at(match))
        told, drawn = self.found()["place"], self.drawn_at(match)
        self.assertLessEqual(max(abs(told["x"] - drawn[0]), abs(told["y"] - drawn[1])), 2, f"{match}: {told} {drawn}")

    def test_it_is_told_where_a_match_will_be(self) -> None:
        self.rests(1)
        for match in range(2, 7):
            self.pointer("key return")
            self.rests(match)
        # Quicker than the page glides, with matches in view on the way.
        for _ in range(4):
            self.pointer("key return")
            time.sleep(0.12)
        self.rests(10)
        for _ in range(5):
            self.pointer("key return")
        self.rests(15)  # In a pane that scrolls by itself.
        self.pointer("key return")
        self.rests(16)


class LandingTest(DetailsCase):
    def test_a_link_opened_behind_brings_its_words(self) -> None:
        self.browser.open("/page")
        self.browser.eval("document.body.innerHTML = '<a id=l href=\"/icon-page?name=Bulbs\" style=\"font-size:60px\">Spring tulips</a>'")
        here = self.browser.snapshot()["activeTabId"]
        self.browser.click_link("#l", modifiers=4)
        # The page is asked for the words, so they come just after the tab.
        words = self.wait(lambda: next((t.get("linkText") for t in self.browser.snapshot()["tabs"] if t["id"] != here), None),
                          "the tab and its link's words")
        self.assertEqual(words, "Spring tulips")
        self.assertEqual(self.browser.snapshot()["activeTabId"], here)


@unittest.skipUnless(os.environ.get("MERLIN_E2E_FULLSCREEN") == "1", "takes the screen; set MERLIN_E2E_FULLSCREEN=1")
class FullScreenTest(DetailsCase):
    def test_a_page_with_the_screen_is_named_and_left(self) -> None:
        self.browser.open("/page")
        self.pointer("front")
        self.browser.eval("""document.documentElement.style.height = document.body.style.height = '100%';
          document.onclick = () => document.documentElement.requestFullscreen().catch(() => {}); 1""")
        full = lambda: self.browser.eval("!!document.fullscreenElement")
        self.pointer("pageclick 700 400")
        time.sleep(0.5)
        if not full():  # The first click may only have given the page the keyboard.
            self.pointer("pageclick 700 400")
        self.wait(full, "the page to have the screen")
        access = self.wait(lambda: self.browser.snapshot().get("access"), "what it says")
        self.assertEqual(access["kind"], "fullscreen")
        self.assertIn("localhost", access["site"])
        self.click("Leave full screen")
        self.wait(lambda: not full() and not self.browser.snapshot().get("access"), "the page to give it back")


class SettingsTest(DetailsCase):
    def reveal(self, setting: str, control: str) -> None:
        """Opens Settings at `setting`, in General, and waits for its row to rest in view."""
        if not self.drawn("Close Settings"):
            self.pointer("key cmd-,")
        self.click("Search Settings")
        self.pointer("shortcut cmd-a")  # what a test before this one looked for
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
        self.pointer("press none 36")  # Return takes the row as it is let go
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
        self.wait(lambda: self.drawn("Hold two of ⌃ ⌥ ⇧ ⌘, with ⌃ or ⌘ among them."), "what a shortcut needs")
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
