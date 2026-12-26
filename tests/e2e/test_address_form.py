"""An address typed into a page's form and sent.

Chromium offers to save it from a window of its own, which Merlin hasn't
got: up to 0.6.19 sending one ended the browser. The shell starts the engine
with the offer off (entry.rs).
"""

from __future__ import annotations

import json
import time
import unittest

from merlin_e2e import MerlinTestCase

ADDRESS = {
    "name": "Ada Lovelace",
    "address-line1": "1600 Amphitheatre Parkway",
    "address-level2": "Mountain View",
    "address-level1": "California",
    "postal-code": "94043",
    "country-name": "United States",
    "tel": "6502530000",
    "email": "ada@example.com",
}
FORM = "<form action='/doc'>" + "".join(
    f"<label>{field}<input id='{field}' name='{field}' autocomplete='{field}'></label><br>" for field in ADDRESS
) + "<button id='send'>Send</button></form>"


class AddressFormTest(MerlinTestCase):
    def test_sending_an_address_leaves_the_browser_running(self) -> None:
        self.browser.open("/page")
        session = self.browser.active_session()
        self.browser.eval(f"document.body.innerHTML = {json.dumps(FORM)}; 0", session)
        # Chromium reads a new form shortly after it appears, and saves only
        # what was typed.
        time.sleep(1)
        for field, value in ADDRESS.items():
            self.browser.eval(f"document.getElementById('{field}').focus()", session)
            for letter in value:
                self.browser.cdp.call("Input.dispatchKeyEvent", {"type": "char", "text": letter}, session)
        typed = self.browser.eval("[...document.querySelectorAll('input')].map(input => input.value)", session)
        self.assertEqual(typed, list(ADDRESS.values()))
        time.sleep(1)
        self.browser.eval("setTimeout(() => document.getElementById('send').click(), 50); 0", session)
        self.wait(lambda: self.browser.active_tab()["url"].startswith(self.server.url("/doc?name=Ada")), "the form to be sent")
        # The offer follows the page that answers.
        time.sleep(2)
        self.assertTrue(self.browser.browserctl("ping").get("ok"), "Merlin to carry on")


class AddressFormWithFeaturesTest(AddressFormTest):
    """Features named on the command line don't bring the offer back."""

    extra_args = ["--enable-features=ApproximateGeolocationPermission"]


if __name__ == "__main__":
    unittest.main()
