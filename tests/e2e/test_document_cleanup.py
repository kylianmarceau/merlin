"""Check connection allowlists while documents with and without policies close."""
from __future__ import annotations

import contextlib
import json
import unittest

from merlin_e2e import Merlin, PageServer


class Documents(PageServer):
    def respond(self, host, path):
        if path in ("/ordinary", "/enforced", "/reported"):
            headers = {"Cache-Control": "no-store"}
            if path != "/ordinary":
                key = "Connection-Allowlist" if path == "/enforced" else "Connection-Allowlist-Report-Only"
                headers[key] = "(response-origin)"
            return 200, "text/html", b"<!doctype html><title>Fetch</title><body>Notes", headers
        if path.startswith("/read/"):
            return 200, "text/plain", b"ok", {"Access-Control-Allow-Origin": "*", "Cache-Control": "no-store"}
        return super().respond(host, path)


class DocumentCleanup(unittest.TestCase):
    def test_scoped_policies(self):
        with contextlib.ExitStack() as cleanup:
            server = cleanup.enter_context(contextlib.closing(Documents()))
            flags = ["--enable-features=MerlinSkipUnusedRestrictionTimers"]
            browser = cleanup.enter_context(contextlib.closing(Merlin(server, extra_args=flags)))
            for path in ("/ordinary", "/enforced", "/reported", "/enforced", "/ordinary"):
                browser.open(path)
                self.assertTrue(browser.eval("window.isSecureContext"))
                for stage in ("initial", "after_frames"):
                    if stage == "after_frames":
                        self.assertTrue(browser.eval("""(async () => {
                            for (let i = 0; i < 12; ++i) {
                                const frame = document.createElement('iframe');
                                const ready = new Promise(resolve => frame.onload = resolve);
                                if (i % 2) frame.srcdoc = '<title>Child</title>';
                                document.body.appendChild(frame);
                                await ready;
                                frame.remove();
                            }
                            return document.getElementsByTagName('iframe').length === 0;
                        })()"""))
                    for host in ("localhost", "127.0.0.1"):
                        url = server.url("/read/" + stage + path, host)
                        before = len(server.requests_to("/read/"))
                        result = browser.eval(f"""fetch({json.dumps(url)}).then(r => r.text(), () => 'blocked')""")
                        blocked = path == "/enforced" and host == "127.0.0.1"
                        self.assertEqual(result, "blocked" if blocked else "ok", (url, stage))
                        self.assertEqual(len(server.requests_to("/read/")), before + (0 if blocked else 1))
