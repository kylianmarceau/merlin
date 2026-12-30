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

import itertools
import json
import os
import sys
import time
import unittest
import urllib.request
from pathlib import Path
from unittest import mock

from merlin_e2e import PageServer
from test_shortcuts import WindowKeysCase

LIST = Path(__file__).parents[2] / "shell/resources/Translation/models.json"
MOZILLA = "https://firefox-settings-attachments.cdn.mozilla.net/"
MODELS = Path(os.environ["MERLIN_E2E_MODELS"]) if os.environ.get("MERLIN_E2E_MODELS") else None

ARTICLE = """<!doctype html><html lang="{lang}"><title>Die letzten Lampen</title>
<h1 id="title">Die letzten Lampen der Küste</h1>
<p id="first">Der Leuchtturm steht seit mehr als hundert Jahren auf dem Felsen, und jeden Abend brennt dort noch ein Licht.</p>
<p id="second">Die Leiterin sagt: <a id="link" href="/german?next">Das Meer ist hier nie still</a>, auch nicht im Sommer.</p>
<p id="far" style="margin-top: 500vh">Am Ende des Weges wartet ein kleines Haus.</p>"""

# Shown in WebKit.
WEBKIT = "apfel.localhost"
# German is always translated, so nothing needs pressing.
ALWAYS = {"translation": json.dumps({"to": "en", "always": ["de"]})}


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
        def german_server() -> GermanServer:
            server = GermanServer()
            engines = {f"http://{WEBKIT}:{server.port}": "webkit"}
            cls.shell_preferences = {**cls.shell_preferences, "siteEngines": json.dumps(engines)}
            return server

        # WindowKeysCase makes its own server: have it make this one.
        with mock.patch("test_shortcuts.PageServer", german_server):
            super().setUpClass()

    def text(self, element: str) -> str:
        return self.browser.eval(f"document.getElementById({element!r}).textContent")


class OfferTest(TranslationCase):
    """What the pill does before anything is translated. No model is served
    here, so asking for one fails as it would without a connection."""

    shell_preferences = {"translation": json.dumps({"to": "en"})}
    OFFER = "This page is in German"
    sites = (f"zeitung{number}.localhost" for number in itertools.count(1))

    def setUp(self) -> None:
        super().setUp()
        self.site = next(self.sites)
        self.browser.open("/german", self.site)
        self.wait(lambda: self.drawn(self.OFFER), "the offer")
        time.sleep(0.4)

    def pick(self, item: str) -> None:
        self.pointer("menu")
        self.pointer(f"pick {item}")
        self.click("Translation options")
        self.wait(lambda: not self.drawn(self.OFFER), "the offer to go")

    def offered(self, path: str, site: str) -> bool:
        self.browser.open(path, site)
        time.sleep(2)
        return self.drawn(self.OFFER)

    def test_a_page_in_ones_own_language_is_left_alone(self) -> None:
        self.browser.open("/page", self.site)
        self.wait(lambda: not self.drawn(self.OFFER), "the offer to go")
        self.assertFalse(self.offered("/page?again", self.site))
        self.assertEqual(self.server.requests_to("/translation/"), [], "nothing is fetched unasked")

    def test_closed_it_stays_closed_on_that_page(self) -> None:
        self.click("Close")
        self.wait(lambda: not self.drawn(self.OFFER), "the offer to go")
        time.sleep(1.5)
        self.assertFalse(self.drawn(self.OFFER))

    def test_never_on_a_site(self) -> None:
        self.pick(f"Never on {self.site}")
        self.assertFalse(self.offered("/german?next", self.site))
        self.assertTrue(self.offered("/german", next(self.sites)), "other sites still offer it")

    def test_a_language_that_does_not_download_says_so(self) -> None:
        if MODELS:
            self.skipTest("a model is served")
        self.click("Translate")
        self.wait(lambda: self.drawn("German didn’t download"), "what went wrong", timeout=20)
        self.assertTrue(self.drawn("Try again"))
        self.assertIn("Leuchtturm", self.text("first"))


class NeverOfferedTest(TranslationCase):
    shell_preferences = {"translation": json.dumps({"to": "en", "never": ["de"]})}

    def test_the_language_is_left_alone(self) -> None:
        self.browser.open("/german", "nie.localhost")
        time.sleep(2.5)
        self.assertFalse(self.drawn(OfferTest.OFFER))


@unittest.skipUnless(MODELS, "needs a model (see the top of this file)")
class FirstTranslationTest(TranslationCase):
    """In a Merlin of its own, which has no language yet."""

    shell_preferences = ALWAYS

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


@unittest.skipUnless(MODELS, "needs a model (see the top of this file)")
class TranslatedTest(TranslationCase):
    shell_preferences = ALWAYS

    def test_a_page_in_webkit(self) -> None:
        # Only Chromium's pages answer DevTools, which `open` waits for.
        self.browser.browserctl("open", url=self.server.url("/german", WEBKIT), where="tab")
        self.wait(lambda: self.server.webkit_requests("/german", WEBKIT), "WebKit to load it")
        self.wait(lambda: self.drawn("Translated from German"), "the pill to say it is done", timeout=60)
        self.assertTrue(any("Last Lamps" in name for name in self.pointer("names").split("\n")), "the tab's title")
        self.click("Show original")
        self.wait(lambda: self.drawn("This page is in German"), "the German page")

    def test_the_original_comes_back_and_goes_again(self) -> None:
        self.browser.open("/german", "zurueck.localhost")
        self.wait(lambda: "lighthouse" in self.text("first").lower(), "the page in English", timeout=60)
        self.click("Show original")
        self.wait(lambda: "Leuchtturm" in self.text("first"), "the German page")
        self.assertEqual(self.browser.eval("document.title"), "Die letzten Lampen")
        self.click("Translate")
        self.wait(lambda: "lighthouse" in self.text("first").lower(), "the page in English again", timeout=30)


del WindowKeysCase, TranslationCase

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
