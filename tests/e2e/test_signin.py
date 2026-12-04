"""Chromium sign-in flows using two loopback sites and a virtual authenticator."""
from __future__ import annotations

import json
from urllib.parse import parse_qs, urlencode, urlsplit

from merlin_e2e import MerlinTestCase


class SignInTest(MerlinTestCase):
    def test_cross_site_sign_in_popup_returns_to_the_opener(self):
        app = self.server.url("", "app.test")
        provider = self.server.url("", "provider.test")
        original = self.server.respond

        def respond(host, path):
            request = urlsplit(path)
            if host == "provider.test" and request.path == "/authorize":
                state = parse_qs(request.query)["state"][0]
                location = app + "/callback?" + urlencode({"state": state, "code": "fixture-code"})
                return 302, "text/plain", b"", {"Location": location}
            if host == "app.test" and request.path == "/callback":
                return 200, "text/html", b"""<!doctype html><script>
                  opener.postMessage(Object.fromEntries(new URLSearchParams(location.search)), location.origin);
                  window.close();
                </script>""", {}
            return original(host, path)

        self.server.respond = respond
        self.addCleanup(setattr, self.server, "respond", original)
        self.browser.open("/page", "app.test")
        session = self.browser.active_session()
        self.browser.eval("""
          window.expectedState = crypto.getRandomValues(new Uint32Array(4)).join('-');
          window.addEventListener('message', event => {
            if (event.origin === location.origin && event.source === window.authPopup &&
                event.data.state === window.expectedState) window.receivedCode = event.data.code;
          });
        """, session)
        url = json.dumps(provider + "/authorize?state=")
        self.browser.cdp.call("Runtime.evaluate", {"userGesture": True, "expression":
            f"window.authPopup = window.open({url} + encodeURIComponent(expectedState), 'signin', 'width=400,height=420')"
        }, session)
        self.wait(lambda: self.browser.eval("window.receivedCode", session) == "fixture-code",
                  "the callback to return its code to the original tab")
        self.wait(lambda: self.browser.eval("window.authPopup.closed", session), "the sign-in popup to close")
        self.assertTrue(self.server.chromium_requests("/authorize?", "provider.test"))

    def test_register_and_use_a_virtual_passkey(self):
        self.browser.open("/page", "localhost")
        session = self.browser.active_session()
        cdp = self.browser.cdp
        cdp.call("WebAuthn.enable", {}, session)
        self.addCleanup(cdp.call, "WebAuthn.disable", {}, session)
        options = {"protocol": "ctap2", "transport": "internal", "hasResidentKey": True,
                   "hasUserVerification": True, "isUserVerified": True}
        auth = cdp.call("WebAuthn.addVirtualAuthenticator", {"options": options}, session)
        self.addCleanup(cdp.call, "WebAuthn.removeVirtualAuthenticator", auth, session)
        self.assertTrue(self.browser.eval("isSecureContext", session))
        result = self.browser.eval("""(async () => {
          const challenge = () => crypto.getRandomValues(new Uint8Array(32));
          const registered = await navigator.credentials.create({publicKey: {
            challenge: challenge(), rp: {id: 'localhost', name: 'Merlin fixture'},
            user: {id: challenge(), name: 'fixture-user', displayName: 'Fixture user'},
            pubKeyCredParams: [{type: 'public-key', alg: -7}],
            authenticatorSelection: {residentKey: 'required', userVerification: 'required'},
            timeout: 10000
          }});
          const signed = await navigator.credentials.get({publicKey: {
            challenge: challenge(), rpId: 'localhost', userVerification: 'required',
            allowCredentials: [{type: 'public-key', id: registered.rawId}], timeout: 10000
          }});
          return {sameId: registered.id === signed.id, type: signed.type,
                  signed: signed.response.signature.byteLength > 0};
        })()""", session)
        self.assertEqual(result, {"sameId": True, "type": "public-key", "signed": True})
        credentials = cdp.call("WebAuthn.getCredentials", auth, session)["credentials"]
        self.assertEqual([c["rpId"] for c in credentials], ["localhost"])
        self.assertGreater(credentials[0]["signCount"], 0)
