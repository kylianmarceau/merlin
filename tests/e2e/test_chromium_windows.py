"""What Chromium would answer from a window anchored to its own browser window.

Merlin's isn't one, and up to 0.6.19 each of these ended the browser: the
offer to save an address sent in a form, and a page asking for a USB, HID,
serial or Bluetooth device. The shell starts the engine without them
(merlin-abi's entry.rs).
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


# Each device API, and how a page asks it for a device.
DEVICES = {
    "usb": "requestDevice({filters: []})",
    "hid": "requestDevice({filters: []})",
    "serial": "requestPort()",
    "bluetooth": "requestDevice({acceptAllDevices: true})",
}


class ChromiumWindowsTest(MerlinTestCase):
    def test_pages_find_no_device_to_ask_for(self) -> None:
        self.browser.open("/page")
        session = self.browser.active_session()
        for device, ask in DEVICES.items():
            with self.subTest(device):
                # As a click would: without one Chromium refuses before it asks.
                answer = self.browser.cdp.call("Runtime.evaluate", {
                    "expression": f"navigator.{device} ? (navigator.{device}.{ask}, 'asked') : 'none'",
                    "userGesture": True, "returnByValue": True}, session)
                self.assertEqual(answer["result"]["value"], "none")
                self.assertTrue(self.browser.browserctl("ping").get("ok"), "Merlin to carry on")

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


class ChromiumWindowsWithFeaturesTest(ChromiumWindowsTest):
    """Features named on the command line don't bring the windows back."""

    extra_args = ["--enable-features=ApproximateGeolocationPermission", "--disable-features=SystemLoopbackAsAecReference"]


if __name__ == "__main__":
    unittest.main()
