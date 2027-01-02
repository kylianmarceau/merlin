"""Site permission prompts and page dialogs, answered as the shell's buttons answer them.

Native code queues each question (merlin_shell_bridge_mac.mm) and the
snapshot carries the current one; the shell's buttons call
`permissions.answer` with its ID and one of its actions, and a typed answer
goes first through `prompts.update`. These tests make the same calls through
shell-call, then check what the page got, and that keys reach the page as
before: the field that had focus keeps it, and Normal-mode keys act again.
A site's own question for a name and a password is answered in the window.

Hardware-dependent cases use a simulated macOS location decision and fake
media devices. Every site still asks through the browser permission prompt.
"""

from __future__ import annotations

import time
import unittest

from merlin_e2e import MerlinTestCase
from test_shortcuts import WindowKeysCase

ASK = """window.asked = 'pending';
getScreenDetails().then(() => { window.asked = 'granted'; }, e => { window.asked = e.name; });"""
STATE = "navigator.permissions.query({name: 'window-management'}).then(s => s.state)"


class PermissionPromptTest(MerlinTestCase):
    # A person's answer stays with the site (Browser.resetPermissions clears
    # only DevTools' overrides), so each question comes from a site of its
    # own: Chromium resolves *.localhost to this Mac and treats it as secure.
    asked_sites = 0

    def new_site(self) -> None:
        PermissionPromptTest.asked_sites += 1
        self.browser.open("/page", f"ask{PermissionPromptTest.asked_sites}.localhost")

    def setUp(self) -> None:
        super().setUp()
        self.new_site()

    def ask(self) -> dict:
        """The page asks, as after a click (the request needs no gesture, but sites make it from one)."""
        self.browser.cdp.call("Runtime.evaluate", {"expression": ASK, "userGesture": True},
                              self.browser.active_session())
        prompt = self.browser.prompt()
        self.assertEqual(prompt["kind"], "permission")
        self.assertEqual(prompt["origin"], self.browser.eval("location.origin"))
        return prompt

    def asked(self) -> str:
        return self.wait(lambda: (v := self.browser.eval("window.asked")) != "pending" and v, "the page's answer")

    def test_allow(self) -> None:
        self.ask()
        self.assertTrue(self.browser.answer_prompt("allow").get("ok"))
        self.assertEqual(self.asked(), "granted")
        self.assertEqual(self.browser.eval(STATE), "granted")
        self.assertIsNone(self.browser.snapshot()["prompt"])

    def test_other_site_grants(self) -> None:
        for name, ask in (("notifications", "Notification.requestPermission()"),
                          ("idle-detection", "IdleDetector.requestPermission()"),
                          ("local-fonts", "queryLocalFonts()")):
            with self.subTest(permission=name):
                self.new_site()
                expression = f"""window.asked = 'pending';
                    {ask}.then(() => window.asked = 'done', e => window.asked = e.name)"""
                self.browser.cdp.call("Runtime.evaluate", {"expression": expression, "userGesture": True},
                                      self.browser.active_session())
                self.assertTrue(self.browser.answer_prompt("allow").get("ok"))
                self.assertEqual(self.asked(), "done")
                state = f"navigator.permissions.query({{name: '{name}'}}).then(s => s.state)"
                self.assertEqual(self.browser.eval(state), "granted")

    def test_block(self) -> None:
        self.ask()
        self.assertTrue(self.browser.answer_prompt("deny").get("ok"))
        self.assertEqual(self.asked(), "NotAllowedError")
        self.assertEqual(self.browser.eval(STATE), "denied")

    def test_not_now_leaves_the_question_open(self) -> None:
        prompt = self.ask()
        self.assertEqual([a["id"] for a in prompt["actions"]][:2], ["dismiss", "deny"])
        self.assertTrue(self.browser.answer_prompt("dismiss").get("ok"))
        self.assertEqual(self.asked(), "NotAllowedError")
        self.assertEqual(self.browser.eval(STATE), "prompt", "dismissing decides nothing")

    def test_refused_answers(self) -> None:
        prompt = self.ask()
        # Too soon: a click meant for the page can't answer it.
        early = self.browser.shell_call("permissions.answer", {"promptId": prompt["id"], "actionId": "allow"})
        self.assertIn("Wait a moment", early.get("error", ""), early)
        self.assertIn("Invalid prompt action", self.browser.answer_prompt("accept").get("error", ""))
        self.assertTrue(self.browser.answer_prompt("deny").get("ok"))
        stale = self.browser.shell_call("permissions.answer", {"promptId": prompt["id"], "actionId": "allow"})
        self.assertIn("no longer active", stale.get("error", ""), stale)
        self.assertEqual(self.browser.eval(STATE), "denied")

    def test_keys_reach_the_page_after_an_answer(self) -> None:
        # A field had focus: it keeps it, and typing goes on in it.
        self.browser.focus("t")
        self.ask()
        self.assertTrue(self.browser.answer_prompt("deny").get("ok"))
        self.press("jk")
        self.wait(lambda: self.browser.eval("document.getElementById('t').value") == "jk", "typing in the field")
        self.assertEqual(self.browser.eval("document.activeElement.id"), "t")
        self.assertEqual(self.browser.scroll_y(), 0)
        # Without one, Normal-mode keys act on the page again.
        self.new_site()
        self.ask()
        self.assertTrue(self.browser.answer_prompt("dismiss").get("ok"))
        self.press("j")
        self.wait(lambda: self.browser.scroll_y() > 0, "j to scroll")
        self.assertEqual(self.browser.snapshot()["modal"]["mode"], "Normal")


class LocationElementCase(MerlinTestCase):
    """The Maps flow: an in-page location button, site consent, then macOS."""

    extra_args = ["--merlin-e2e-location"]

    def grant_location(self, action: str) -> dict:
        self.browser.cdp.call("Emulation.setGeolocationOverride",
                              {"latitude": 1, "longitude": 2, "accuracy": 5},
                              self.browser.active_session())
        self.browser.eval("""document.body.replaceChildren(document.createElement('geolocation'));
            window.geo = document.querySelector('geolocation');""")
        self.wait(lambda: self.browser.eval("geo.isValid"), "the in-page location button to be clickable")
        x, y = self.browser.eval("""(() => { const r = geo.getBoundingClientRect();
            return [r.x + r.width / 2, r.y + r.height / 2]; })()""")
        for event in ("mousePressed", "mouseReleased"):
            self.browser.cdp.call("Input.dispatchMouseEvent", {
                "type": event, "x": x, "y": y, "button": "left", "clickCount": 1,
            }, self.browser.active_session())
        prompt = self.browser.prompt()
        self.assertIn(action, [a["id"] for a in prompt["actions"]])
        self.assertTrue(self.browser.answer_prompt(action).get("ok"))
        followup = self.browser.prompt()
        self.assertNotEqual(prompt["id"], followup["id"])
        self.assertEqual([a["id"] for a in followup["actions"]], ["dismiss"])
        invalid = self.browser.shell_call("permissions.answer", {
            "promptId": followup["id"], "actionId": action,
        })
        self.assertIn("Invalid prompt action", invalid.get("error", ""))
        return followup


class LocationAllowedTest(LocationElementCase):
    def test_allow_this_time_then_allow_in_macos(self) -> None:
        self.browser.open("/page", "location.localhost")
        self.grant_location("once")
        (self.browser.profile / "location-response").write_text("allow")
        self.wait(lambda: self.browser.eval("geo.position?.coords.latitude === 1"),
                  "the page to receive the simulated position")
        self.assertIsNone(self.browser.snapshot()["prompt"])


class LocationBlockedTest(LocationElementCase):
    def test_allow_every_visit_then_block_in_macos(self) -> None:
        self.browser.open("/page", "location.localhost")
        waiting = self.grant_location("allow")
        (self.browser.profile / "location-response").write_text("deny")
        blocked = self.wait(lambda: (p := self.browser.snapshot()["prompt"]) and
                            p["id"] != waiting["id"] and p, "the macOS settings prompt")
        self.assertEqual([a["id"] for a in blocked["actions"]], ["dismiss", "settings"])
        self.assertTrue(self.browser.answer_prompt("dismiss").get("ok"))
        self.assertIsNone(self.browser.snapshot()["prompt"])


class LocationCancelledTest(LocationElementCase):
    def test_navigation_while_macos_is_asking(self) -> None:
        self.browser.open("/page", "cancel-location.localhost")
        pending = self.grant_location("once")
        self.browser.open("/page", "other.localhost")
        self.assertIsNone(self.browser.snapshot()["prompt"])
        (self.browser.profile / "location-response").write_text("allow")
        stale = self.browser.shell_call("permissions.answer", {
            "promptId": pending["id"], "actionId": "allow",
        })
        self.assertIn("no longer active", stale.get("error", ""))
        # A new request on the new page must still get its own decision.
        self.browser.cdp.call("Runtime.evaluate", {"expression": ASK, "userGesture": True},
                              self.browser.active_session())
        self.assertTrue(self.browser.answer_prompt("allow").get("ok"))
        self.wait(lambda: self.browser.eval("window.asked === 'granted'"), "the new page's grant")


class LocationAccuracyTest(MerlinTestCase):
    extra_args = ["--enable-features=ApproximateGeolocationPermission", "--merlin-e2e-location"]

    def test_regular_location_grants_with_accuracy_options(self) -> None:
        for action in ("once", "allow"):
            with self.subTest(action=action):
                self.browser.open("/page", f"accuracy-{action}.localhost")
                self.browser.cdp.call("Emulation.setGeolocationOverride",
                                      {"latitude": 1, "longitude": 2, "accuracy": 5},
                                      self.browser.active_session())
                self.browser.cdp.call("Runtime.evaluate", {"userGesture": True, "expression": """
                    navigator.geolocation.getCurrentPosition(
                        p => window.located = true, e => window.located = e.message);"""},
                    self.browser.active_session())
                self.assertIn("precise location", self.browser.prompt()["message"])
                self.assertTrue(self.browser.answer_prompt(action).get("ok"))
                self.wait(lambda: self.browser.eval("window.located === true"), "the location result")
                self.assertIsNone(self.browser.snapshot()["prompt"])


class MediaPermissionTest(MerlinTestCase):
    # The fake "default" shares its device ID with the real system default.
    # Chromium queries its macOS input parameters before creating the stream.
    preferences = {"media": {"audio_input": {"user_preference_ranking": ["Fake Audio Input 1"]}}}
    # Echo cancellation can open a real CoreAudio output for its reference
    # signal even with a fake capture device. Keep this permission fixture
    # entirely on simulated streams.
    extra_args = ["--use-fake-device-for-media-stream", "--disable-audio-input", "--disable-audio-output",
                  "--disable-features=SystemLoopbackAsAecReference"]

    def test_camera_microphone_and_grouped_grants(self) -> None:
        audio = "{echoCancellation:false,noiseSuppression:false,autoGainControl:false}"
        for device, constraints, expected in (("camera", "{video:true}", ["video"]),
                                              ("microphone", f"{{audio:{audio}}}", ["audio"]),
                                              ("both", f"{{audio:{audio},video:true}}", ["audio", "video"])):
            for action in ("once", "allow"):
                with self.subTest(device=device, action=action):
                    self.browser.open("/page", f"{device}-{action}.localhost")
                    self.browser.eval(f"""window.tracks = null;
                        navigator.mediaDevices.getUserMedia({constraints}).then(stream => {{
                          window.tracks = stream.getTracks().map(t => t.kind).sort();
                          stream.getTracks().forEach(t => t.stop());
                        }}, e => {{ window.tracks = e.name; }}); void 0""")
                    self.assertTrue(self.browser.answer_prompt(action).get("ok"))
                    for track in expected:
                        name = {"audio": "microphone", "video": "camera"}[track]
                        state = f"navigator.permissions.query({{name: '{name}'}}).then(s => s.state)"
                        self.wait(lambda: self.browser.eval(state) == "granted", f"the {name} grant")
                    actual = self.wait(lambda: self.browser.eval("window.tracks"),
                                       "the media request to return live tracks")
                    self.assertEqual(actual, expected)
                    self.assertIsNone(self.browser.snapshot()["prompt"])


class PageDialogTest(MerlinTestCase):
    """alert, confirm and prompt: the page waits for the answer."""

    def start(self, expression: str) -> dict:
        # The dialog blocks the page's script, so start it after this call returns.
        self.browser.eval(f"window.result = 'pending'; setTimeout(() => {{ window.result = {expression}; }})")
        return self.browser.prompt()

    def result(self):
        return self.wait(lambda: (v := self.browser.eval("window.result")) != "pending" and [v], "the dialog's result")[0]

    def test_confirm(self) -> None:
        prompt = self.start("confirm('Delete it?')")
        self.assertEqual(prompt["kind"], "confirm")
        self.assertEqual(prompt["message"], "Delete it?")
        self.assertTrue(self.browser.answer_prompt("accept").get("ok"))
        self.assertIs(self.result(), True)
        self.start("confirm('Delete it?')")
        self.assertTrue(self.browser.answer_prompt("cancel").get("ok"))
        self.assertIs(self.result(), False)

    def test_prompt_takes_the_typed_answer(self) -> None:
        prompt = self.start("prompt('Name?', 'default')")
        self.assertEqual(prompt["input"]["defaultValue"], "default")
        self.assertTrue(self.browser.shell_call("prompts.update", {"promptId": prompt["id"], "text": "Merlin"}).get("ok"))
        self.assertTrue(self.browser.answer_prompt("accept").get("ok"))
        self.assertEqual(self.result(), "Merlin")

    def test_alert_and_keys_afterwards(self) -> None:
        self.browser.focus("t")
        self.start("alert('Saved') || 'closed'")
        self.assertTrue(self.browser.answer_prompt("accept").get("ok"))
        self.assertEqual(self.result(), "closed")
        self.press("jk")
        self.wait(lambda: self.browser.eval("document.getElementById('t').value") == "jk", "typing in the field")


class PasswordTest(WindowKeysCase):
    def sign_in(self, name: str, password: str) -> None:
        self.click("User name")
        self.pointer(f"type {name}")
        self.pointer("key return")  # on to the password
        self.pointer(f"type {password}")

    def test_a_typed_password_can_be_looked_at_and_a_wrong_one_says_so(self) -> None:
        self.pointer("front")  # a window behind another app's hides the word again
        self.browser.browserctl("open", url=self.server.url("/members"), where="tab")
        self.wait(lambda: self.drawn("Password"), "the site's question")
        time.sleep(0.6)  # it takes no answer in its first half second
        self.assertEqual(self.pointer("find Hide what you typed"), "none")
        self.sign_in("ada", "rose")
        self.click("Show what you typed")
        self.wait(lambda: self.drawn("Hide what you typed"), "the password to be readable")
        self.click("Sign In")
        # The site asks again: why, and with the password hidden and empty.
        refused = "That user name and password weren't accepted."
        self.wait(lambda: self.drawn(refused), "what was wrong")
        self.assertTrue(self.drawn("Show what you typed"))
        time.sleep(0.6)
        self.click("User name")
        self.pointer("shortcut cmd-a")
        self.sign_in("ada", "tulip")
        self.wait(lambda: not self.drawn(refused), "it to go once something else is typed")
        self.click("Sign In")
        self.active("Members")
        self.wait(lambda: not self.drawn("Password"), "the question to close")


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
