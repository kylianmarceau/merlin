"""Cost of an offline filter list refresh on an isolated, fresh profile."""
from __future__ import annotations

import contextlib
import time

from merlin_e2e import Merlin, PageServer, wait_until
from probe_efficiency import report
from probe_runtime import Measurements


class Refresh(Measurements):
    @contextlib.contextmanager
    def offline(self, automatic=False):
        with contextlib.ExitStack() as cleanup:
            self.server = cleanup.enter_context(contextlib.closing(PageServer()))
            # Keep localhost available for the test. Fail all external DNS
            # lookups, including every update endpoint, inside this browser.
            args = ["--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost",
                    "--no-proxy-server", "--disable-background-networking", "--disable-component-update"]
            prefs = {"merlin": {"adblock": {"updates": automatic}}}
            self.m = cleanup.enter_context(contextlib.closing(
                Merlin(self.server, extra_args=args, preferences=prefs, implicit_start=True, throttle_inactive=True)))
            self.ok(self.m.browserctl("open", where="current", url=self.server.url("/doc")))
            wait_until(lambda: self.blocker()["status"].startswith("Ad blocking ready"), message="initial rules")
            self.assertEqual(self.blocker()["automatic"], automatic)
            time.sleep(4)
            yield

    def blocker(self):
        reply = self.m.shell_call("settings.get")
        self.ok(reply)
        return reply["result"]["adblock"]

    def test_offline(self):
        with self.offline():
            initial = self.blocker()
            report(stage="refresh-initial", **self.memory(1))
            before = self.sample()
            self.ok(self.m.shell_call("settings.set", {"key": "adblockRefresh", "value": True}))
            wait_until(lambda: self.blocker()["updateStatus"].startswith("Could not refresh lists"),
                       message="offline refresh failure", interval=.025, timeout=15)
            self.resources("refresh-work", before, self.sample())
            report(stage="refresh-after", **self.memory(.3))
            report(stage="refresh-settled", **self.memory(6))
            final = self.blocker()
            self.assertEqual(initial["status"], final["status"])
            self.assertEqual(initial["lastUpdate"], final["lastUpdate"])
