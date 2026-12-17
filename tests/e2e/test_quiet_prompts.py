"""A quiet question: with Chromium's quieter messaging on, a site's
notification request waits on the address field's request chip instead of
opening over the page, and pressing the chip shows it.

The chip is pressed through background_app.m (MERLIN_E2E_POINTER), the
answer given as the question's button gives it.
"""

from __future__ import annotations

import shutil
import tempfile
import unittest
from pathlib import Path

from merlin_e2e import Merlin, MerlinTestCase, PageServer, wait_until

ASK = """window.asked = 'pending';
Notification.requestPermission().then(answer => { window.asked = answer; });"""


class QuietPromptTest(MerlinTestCase):
    preferences = {"profile": {"content_settings": {"enable_quiet_permission_ui": {"notifications": True}}}}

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
        wait_until(result.exists, message=f"the window to answer {command!r}")
        return result.read_text()

    def test_a_quiet_request_waits_on_the_chip(self) -> None:
        self.browser.open("/page", "quiet.localhost")
        self.browser.cdp.call("Runtime.evaluate", {"expression": ASK, "userGesture": True},
                              self.browser.active_session())
        prompt = self.browser.prompt()
        self.assertEqual(prompt["kind"], "permission")
        self.assertTrue(prompt.get("quiet"), prompt)
        actions = [a["label"] for a in prompt["actions"]]
        # Nothing opens over the page: the chip holds the question.
        self.wait(lambda: self.pointer("find Permission") != "none", "the request chip")
        self.assertTrue(all(self.pointer(f"find {title}") == "none" for title in actions), actions)
        x, y, w, h = (float(v) for v in self.pointer("find Permission").split())
        self.pointer(f"click {x + w / 2} {y + h / 2}")
        self.wait(lambda: self.pointer(f"find {actions[-1]}") != "none", "the question to show")
        self.assertTrue(self.browser.answer_prompt("allow").get("ok"))
        self.assertEqual(self.wait(lambda: (v := self.browser.eval("window.asked")) != "pending" and v,
                                   "the page's answer"), "granted")
        self.wait(lambda: self.pointer("find Permission") == "none", "the chip to go")


if __name__ == "__main__":
    unittest.main()
