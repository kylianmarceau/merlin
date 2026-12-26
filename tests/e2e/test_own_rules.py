"""Your own blocking rules: they are checked as they are typed, block and hide
at once, and an exception of yours holds against every list.
"""

from __future__ import annotations

import unittest

from merlin_e2e import MerlinTestCase


class OwnRulesTest(MerlinTestCase):
    def setUp(self) -> None:
        super().setUp()
        self.wait(self.ready, "the bundled blocking rules to be ready", timeout=20)
        self.addCleanup(self.rules, [])

    def ready(self) -> bool:
        return self.adblock()["status"].startswith("Ad blocking ready")

    def adblock(self) -> dict:
        return self.browser.shell_call("settings.get")["result"]["adblock"]

    def rules(self, rules: list[str]) -> None:
        reply = self.browser.shell_call("adblock.setRules", {"rules": rules})
        self.assertTrue(reply.get("ok"), reply)

    def ad(self) -> str:
        self.browser.open("/ads")
        return self.wait(lambda: (s := self.browser.eval("document.getElementById('state').textContent")) != "waiting" and s,
                         "the ad's script to load or fail")

    def display(self, selector: str) -> str:
        return self.browser.eval(f"getComputedStyle(document.querySelector({selector!r})).display")

    def test_an_exception_of_yours_beats_the_lists(self) -> None:
        self.assertEqual(self.ad(), "blocked")
        self.rules(["@@||googlesyndication.com^"])
        self.wait(lambda: self.ad() == "loaded", "your exception to let it through", timeout=20)
        self.rules([])
        self.wait(lambda: self.ad() == "blocked", "the lists to hold again", timeout=20)

    def test_a_rule_hides_part_of_a_site(self) -> None:
        self.rules(["localhost##.article"])
        self.assertEqual(self.adblock()["rules"], ["localhost##.article"])

        def gone() -> bool:
            self.browser.open("/ads")
            return self.display(".article") == "none"
        self.wait(gone, "your rule to hide it", timeout=20)

    def test_each_rule_is_checked(self) -> None:
        def problem(rule: str) -> str:
            return self.browser.shell_call("adblock.checkRule", {"rule": rule})["result"]["problem"]
        self.assertEqual(problem("||ads.example^"), "")
        self.assertEqual(problem("example.com##.promo"), "")
        self.assertIn("selector", problem("example.com##.promo["))


if __name__ == "__main__":
    unittest.main()
