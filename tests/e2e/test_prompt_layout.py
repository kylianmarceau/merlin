"""The actual prompt controls must fit when the page supplies a long message."""

import json
import unittest

from merlin_e2e import Merlin, PageServer, wait_until


class CompactPromptTest(unittest.TestCase):
    def test_long_prompt_keeps_response_and_both_buttons_visible(self):
        server = PageServer()
        self.addCleanup(server.close)
        browser = Merlin(server, extra_args=["--window-size=600,400"],
                         extra_env={"MERLIN_E2E_ANSWER_VISIBLE_PROMPT": "1"})
        self.addCleanup(browser.close)
        browser.open("/page")
        browser.eval("setTimeout(() => { window.result = prompt('A long question. '.repeat(500), 'answer'); })")
        browser.prompt()
        wait_until(lambda: browser.snapshot().get("prompt") is None,
                   message="the visible OK button to answer the prompt")
        self.assertEqual(browser.eval("window.result"), "answer")

    def test_webkit_long_prompt_keeps_its_message_scrollable_and_response_visible(self):
        server = PageServer()
        self.addCleanup(server.close)
        engines = {server.url("", "wk.localhost"): "webkit"}
        browser = Merlin(server, extra_args=["--window-size=600,400", "-MerlinShell.siteEngines",
                                              json.dumps(json.dumps(engines))],
                         extra_env={"MERLIN_E2E_ANSWER_VISIBLE_PROMPT": "1"})
        self.addCleanup(browser.close)
        browser.browserctl("open", url=server.url("/wk-long-prompt", "wk.localhost"), where="tab")
        wait_until(lambda: server.webkit_requests("/wk-prompt-result/answer", "wk.localhost"),
                   message="the visible WebKit prompt to return the field text")
