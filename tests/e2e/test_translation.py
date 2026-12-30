"""Translating pages: when one is offered it, what the pill and the page
controls do, and a real translation from the download to the words.

The real one needs a German model, about 24 MB, which isn't in the repository:

    MERLIN_E2E_MODELS=<folder> scripts/run_e2e_tests.sh test_translation

The folder holds the files that shell/resources/Translation/models.json lists
for German to English, under their own names; `python3
tests/e2e/test_translation.py fetch <folder>` gets them from Mozilla. Without
it those tests are skipped, and the rest need no model.
"""

from __future__ import annotations

import json
import os
import sys
import time
import unittest
import urllib.request
from pathlib import Path

from merlin_e2e import Merlin, PageServer
from test_page_controls import PageControlsCase
from test_shortcuts import WindowKeysCase

LIST = Path(__file__).parents[2] / "shell/resources/Translation/models.json"
MOZILLA = "https://firefox-settings-attachments.cdn.mozilla.net/"
MODELS = Path(os.environ["MERLIN_E2E_MODELS"]) if os.environ.get("MERLIN_E2E_MODELS") else None

ARTICLE = """<!doctype html><html lang="{lang}"><title>Die letzten Lampen</title>
<h1 id="title">Die letzten Lampen der Küste</h1>
<p id="first">Der Leuchtturm steht seit mehr als hundert Jahren auf dem Felsen, und jeden Abend brennt dort noch ein Licht.</p>
<p id="second">Die Leiterin sagt: <a id="link" href="/german?next">Das Meer ist hier nie still</a>, auch nicht im Sommer.</p>
<p id="far" style="margin-top: 500vh">Am Ende des Weges wartet ein kleines Haus.</p>"""


def german_files() -> list[dict]:
    records = json.loads(LIST.read_text())["data"]
    return [r for r in records if (r["sourceLanguage"], r["targetLanguage"]) == ("de", "en")]


class GermanServer(PageServer):
    """German pages, and the models as Mozilla serves them."""

    def respond(self, host: str, path: str) -> tuple[int, str, bytes, dict]:
        if path.startswith("/german"):
            return 200, "text/html; charset=utf-8", ARTICLE.format(lang="de").encode(), {}
        if path.startswith("/translation/"):
            file = MODELS / path.rsplit("/", 1)[1] if MODELS else None
            if file and file.is_file():
                return 200, "application/zstd", file.read_bytes(), {}
            return 404, "text/plain", b"", {}
        return super().respond(host, path)


class TranslationCase(WindowKeysCase):
    @classmethod
    def setUpClass(cls) -> None:
        # WindowKeysCase makes its own server: give it this one.
        import test_shortcuts
        test_shortcuts.PageServer, before = GermanServer, test_shortcuts.PageServer
        try:
            super().setUpClass()
        finally:
            test_shortcuts.PageServer = before

    def text(self, element: str) -> str:
        return self.browser.eval(f"document.getElementById({element!r}).textContent")


@unittest.skipUnless(MODELS, "needs a model (see the top of this file)")
class TranslatedTest(TranslationCase):
    """German is always translated, so this needs nothing pressed."""

    shell_preferences = {"translation": json.dumps({"to": "en", "always": ["de"]})}

    def test_a_page_is_translated_from_the_download_on(self) -> None:
        started = time.monotonic()
        self.browser.open("/german", "leuchtturm.localhost")
        self.wait(lambda: "lighthouse" in self.text("first").lower(), "the page in English", timeout=60)
        print(f"\nthe first page took {time.monotonic() - started:.1f} s with its download")
        self.wait(lambda: "sea" in self.text("link").lower(), "the link's words")
        self.assertIn("Haus", self.text("far"), "it is far below")
        self.browser.eval("far.scrollIntoView(); 0")
        self.wait(lambda: "house" in self.text("far").lower(), "what is scrolled to")
        self.wait(lambda: "lamps" in self.browser.eval("document.title").lower(), "the tab's title")
        fetched = [r.path for r in self.server.requests_to("/translation/")]
        self.assertEqual(len(fetched), len(german_files()))
        started = time.monotonic()
        self.browser.eval("link.click(); 0")
        self.wait(lambda: self.browser.eval("location.search") == "?next" and "lighthouse" in self.text("first").lower(),
                  "the next page", timeout=30)
        print(f"the next took {time.monotonic() - started:.1f} s")
        self.browser.command("reload")
        time.sleep(0.3)
        self.wait(lambda: "lighthouse" in self.text("first").lower(), "the page after a reload", timeout=30)
        self.assertEqual(len(self.server.requests_to("/translation/")), len(fetched), "a model comes once")


del WindowKeysCase, PageControlsCase

if __name__ == "__main__":
    if sys.argv[1:2] == ["fetch"]:
        folder = Path(sys.argv[2])
        folder.mkdir(parents=True, exist_ok=True)
        for record in german_files():
            location = record["attachment"]["location"]
            urllib.request.urlretrieve(MOZILLA + location, folder / location.rsplit("/", 1)[1])
            print(folder / location.rsplit("/", 1)[1])
    else:
        unittest.main()
