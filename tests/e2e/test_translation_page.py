"""The script that reads a page's words and puts a translation in their place
(shell/resources/Translation/page.js), in a real page but with a stand-in for
the translator: it turns letters to capitals, or puts the parts of a sentence
the other way round, so what the page does with an answer can be checked.
"""

from __future__ import annotations

import json
import re
import time
import unittest
from pathlib import Path

from merlin_e2e import MerlinTestCase

SCRIPT = (Path(__file__).parents[2] / "shell/resources/Translation/page.js").read_text()

PAGE = """
<h1 id=h>Die <em>letzten</em> Lampen</h1>
<p id=plain>Ein   ganz
  einfacher Satz.</p>
<p id=mixed>Der <a id=link href="#x" title="Zum Bund">Bundestag</a> hat <b>gestern</b> &amp; heute &lt;viel&gt; <code>let x = 1</code> beschlossen.</p>
<div id=run>Text vor dem Absatz <span>und mehr</span><p id=inner>Ein Absatz darin</p>Text nach dem Absatz</div>
<p id=lines style="white-space: pre-wrap">Erste Zeile
Zweite Zeile</p>
<p id=split>Hallo <!-- -->Welt</p>
<p id=never translate=no>Bleibt wie es ist</p>
<pre id=code>Nicht anfassen</pre>
<p id=numbers>12 345</p>
<input id=field placeholder="Suche hier" value="Mein Text">
<select id=menu><option value=a>Erste Wahl</option><option id=bare>Ohne Wert</option></select>
<div id=shut style="display:none"><span>Noch versteckt</span></div>
<p id=below style="margin-top: 400vh">Weit unten auf der Seite</p>
"""


def louder(html: str) -> str:
    """Every letter outside a tag and an entity as a capital."""
    return re.sub(r"(<[^>]*>|&\w+;)|([^<&]+)", lambda m: m[1] or m[2].upper(), html)


def turned(html: str) -> str:
    """The top level's parts the other way round."""
    parts, depth, start = [], 0, 0
    for tag in re.finditer(r"<(/?)(\w+)[^>]*>", html):
        if depth == 0 and tag.start() > start:
            parts.append(html[start:tag.start()])
        if depth == 0:
            start = tag.start()
        depth += 0 if tag[2] == "img" else -1 if tag[1] else 1
        if depth == 0:
            parts.append(html[start:tag.end()])
            start = tag.end()
    return "".join(reversed([*parts, html[start:]]))


class TranslationPageTest(MerlinTestCase):
    def setUp(self) -> None:
        super().setUp()
        self.browser.open("/page")
        self.browser.eval(f"document.title = 'Die Seite'; document.documentElement.lang = 'de'; document.body.innerHTML = {json.dumps(PAGE)}; 0")
        self.before = self.html()
        # The page's own hold on its nodes, as a framework has.
        self.browser.eval("window.held = [...document.body.querySelectorAll('*')].map((e) => [e, [...e.childNodes]]); 0")
        self.tab = self.browser.snapshot()["activeTabId"]
        self.assertIsNone(self.run_script(SCRIPT))

    def html(self) -> str:
        return self.browser.eval("document.body.innerHTML")

    def text(self, element: str) -> str:
        return self.browser.eval(f"document.getElementById({element!r}).textContent")

    def run_script(self, script: str):
        answer = self.browser.shell_call("pages.run", {"tabId": self.tab, "script": script})
        self.assertTrue(answer["ok"], answer)
        return answer.get("result")

    def ask(self, act: str, given=None) -> dict:
        answer = json.loads(self.run_script(f"merlinTranslation({act!r}, {json.dumps(given)})"))
        self.assertNotIn("error", answer)
        return answer

    def translate(self, translator=louder) -> dict:
        """Everything near the screen, as the shell does it."""
        taken = self.ask("start")
        for _ in range(30):
            if not taken["units"]:
                return taken
            taken = self.ask("next", [[unit, translator(html)] for unit, html in taken["units"]])
        self.fail("it never came to an end")

    def test_it_says_what_the_page_is_written_in(self) -> None:
        seen = self.ask("look")
        self.assertEqual((seen["says"], seen["refuses"], seen["on"]), ("de", False, False))
        self.assertIn("Ein ganz einfacher Satz.", seen["words"])
        for hidden in ("Nicht anfassen", "Noch versteckt", "let x"):
            self.assertNotIn(hidden, seen["words"])

    def test_words_change_and_nothing_else_does(self) -> None:
        left = self.translate()
        self.assertEqual(self.text("h"), "DIE LETZTEN LAMPEN")
        self.assertEqual(self.text("plain"), "EIN GANZ EINFACHER SATZ.")
        self.assertEqual(self.text("mixed"), "DER BUNDESTAG HAT GESTERN & HEUTE <VIEL> let x = 1 BESCHLOSSEN.")
        self.assertEqual(self.text("run"), "TEXT VOR DEM ABSATZ UND MEHREIN ABSATZ DARINTEXT NACH DEM ABSATZ")
        self.assertEqual(self.text("lines"), "ERSTE ZEILE\nZWEITE ZEILE")
        self.assertEqual(self.text("split"), "HALLO WELT")
        self.assertEqual(self.text("never"), "Bleibt wie es ist")
        self.assertEqual(self.text("code"), "Nicht anfassen")
        self.assertEqual(self.browser.eval("[link.title, link.getAttribute('href'), field.placeholder, field.value]"),
                         ["ZUM BUND", "#x", "SUCHE HIER", "Mein Text"])
        self.assertEqual(self.browser.eval("[...menu.options].map((o) => [o.text, o.value])"),
                         [["ERSTE WAHL", "a"], ["Ohne Wert", "Ohne Wert"]])
        self.assertEqual(self.browser.eval("document.title"), "DIE SEITE")
        self.assertEqual(self.text("shut"), "Noch versteckt", "it isn't shown")
        self.assertEqual(self.text("below"), "Weit unten auf der Seite", "it is far below")
        self.assertGreaterEqual(left["far"], 2)
        # No node the page made is gone, so its own scripts can go on.
        self.assertTrue(self.browser.eval("held.every(([e, nodes]) => e.isConnected && nodes.every((n) => n.parentNode === e))"))

    def test_the_original_comes_back_exactly(self) -> None:
        for translator in (louder, turned):
            self.translate(translator)
            self.assertNotEqual(self.html(), self.before)
            self.assertEqual(self.ask("stop"), {"off": True})
            self.assertEqual(self.html(), self.before)
            self.assertEqual(self.browser.eval("document.title"), "Die Seite")
            self.assertTrue(self.browser.eval("held.every(([e, nodes]) => nodes.every((n, i) => e.childNodes[i] === n))"))

    def test_elements_go_where_the_translation_has_them(self) -> None:
        self.translate(turned)
        self.assertEqual(self.browser.eval("mixed.textContent.replace(/\\s+/g, ' ').trim()"),
                         "beschlossen.let x = 1 & heute <viel> gestern hat BundestagDer")
        self.assertEqual(self.browser.eval("mixed.querySelector('b').textContent"), "gestern")
        self.assertTrue(self.browser.eval("mixed.querySelector('a') === held.find(([e]) => e.id === 'link')[0]"))

    def test_an_element_in_two_places_is_made_twice(self) -> None:
        self.translate(lambda html: html.replace('<span id="0">letzten</span>', '<span id="0">very</span> <span id="0">last</span>')
                       .replace('<span id="7">', ""))
        self.assertEqual(self.browser.eval("[...h.querySelectorAll('em')].map((e) => e.textContent)"), ["very", "last"])
        self.ask("stop")
        self.assertEqual(self.html(), self.before)

    def test_markup_in_an_answer_stays_text_or_goes(self) -> None:
        self.translate(lambda html: '<img src=x onerror="window.bad=1"><script>window.bad=1</script>&lt;b&gt;ok&lt;/b&gt;')
        self.assertEqual(self.browser.eval("[document.scripts.length, document.images.length, typeof window.bad]"),
                         [0, 0, "undefined"])
        self.assertIn("<b>ok</b>", self.text("plain"))

    def test_what_the_page_adds_later_is_taken_up(self) -> None:
        self.translate()
        self.browser.eval("""(() => {
            const p = document.createElement('p'); p.id = 'late'; p.textContent = 'Spät dazu gekommen';
            document.body.prepend(p);
            plain.firstChild.nodeValue = 'Ein neuer Satz.';
            shut.style.display = '';
            field.placeholder = 'Andere Suche';
        })(); 0""")
        time.sleep(0.1)
        taken = self.ask("next", [])
        asked = {html for _, html in taken["units"]}
        self.assertEqual(asked, {"Spät dazu gekommen", "Ein neuer Satz.", "Andere Suche", '<span id="0">Noch versteckt</span>'})
        self.ask("next", [[unit, louder(html)] for unit, html in taken["units"]])
        self.assertEqual((self.text("late"), self.text("plain")), ("SPÄT DAZU GEKOMMEN", "EIN NEUER SATZ."))
        self.assertEqual(self.ask("next", [])["units"], [], "it takes its own words for new ones")
        self.ask("stop")
        self.assertEqual((self.text("late"), self.text("plain")), ("Spät dazu gekommen", "Ein neuer Satz."))

    def test_words_changed_while_away_are_asked_for_again(self) -> None:
        taken = self.ask("start")
        self.browser.eval("plain.firstChild.nodeValue = 'Inzwischen anders.'; 0")
        units = [[unit, louder(html)] for unit, html in taken["units"]]
        seen = []
        while taken["units"]:
            taken = self.ask("next", units)
            seen += [html for _, html in taken["units"]]
            units = [[unit, louder(html)] for unit, html in taken["units"]]
        self.assertIn("Inzwischen anders.", seen)
        self.assertEqual(self.text("plain"), "INZWISCHEN ANDERS.")

    def test_scrolling_brings_the_rest(self) -> None:
        self.translate()
        self.browser.eval("below.scrollIntoView(); 0")
        taken = self.ask("next", [])
        self.assertEqual([html for _, html in taken["units"]], ["Weit unten auf der Seite"])

    def test_the_page_can_not_see_it(self) -> None:
        self.assertEqual(self.browser.eval("typeof merlinTranslation"), "undefined")


del MerlinTestCase

if __name__ == "__main__":
    unittest.main()
