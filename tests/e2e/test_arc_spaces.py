"""Bringing spaces from Arc: each keeps its look, its folders become closed
groups and its tabs stay asleep, wherever the window was.
"""

from __future__ import annotations

import json
import time
import unittest

from test_shortcuts import WindowKeysCase

TITLE = "Bring your spaces from Arc"


def color(red: float, green: float, blue: float) -> dict:
    return {"red": red, "green": green, "blue": blue, "alpha": 1}


def sidebar(url) -> dict:
    """Arc's own file, for two made-up spaces."""
    items: list = []

    def tab(parent: str, name: str) -> None:
        item = f"tab-{name}"
        items.extend([item, {"id": item, "parentID": parent,
                             "data": {"tab": {"savedURL": url(f"/icon-page?name={name}"), "savedTitle": name}}}])

    def folder(item: str, parent: str, name: str) -> None:
        items.extend([item, {"id": item, "parentID": parent, "title": name, "data": {"list": {}}}])

    def space(key: str, name: str, icon: dict, shade: dict) -> list:
        return [key, {"id": key, "title": name, "profile": {"default": True},
                      "containerIDs": ["unpinned", f"{key}-open", "pinned", f"{key}-kept"],
                      "customInfo": {"iconType": icon, "windowTheme": {"background": {"single": {"_0": {"style": {
                          "color": {"_0": {"blendedSingleColor": {"_0": {"color": shade}}}}}}}}}}}]

    tab("top", "Mail")
    folder("trip", "a-kept", "Trips")
    tab("trip", "Kyoto")
    tab("trip", "Oslo")
    tab("a-kept", "Recipes")
    tab("a-open", "Harbour")
    tab("b-open", "Board")
    spaces = space("a", "Personal", {"emoji_v2": "🚀"}, color(0.2, 0.6, 0.5))
    spaces += space("b", "Work", {"icon": "star"}, color(0.8, 0.4, 0.2))
    return {"sidebar": {"containers": [{"global": {}}, {
        "topAppsContainerIDs": [{"default": True}, "top"], "spaces": spaces, "items": items}]}}


class ArcSpacesTest(WindowKeysCase):
    def setUp(self) -> None:
        super().setUp()
        arc = self.browser.dir / "Library" / "Application Support" / "Arc"
        arc.mkdir(parents=True, exist_ok=True)
        (arc / "StorableSidebar.json").write_text(json.dumps(sidebar(self.server.url)))
        self.browser.command("vertical-tabs on")
        self.browser.open("/page")

    def tabs(self) -> dict[str, dict]:
        return {tab["title"]: tab for tab in self.browser.snapshot()["tabs"]}

    def open_sheet(self) -> None:
        self.pointer("key cmd-,")
        self.wait(lambda: self.drawn("Close Settings"), "Settings")
        self.click("Search Settings")
        self.pointer("type spaces from arc")
        self.wait(lambda: self.drawn(f"{TITLE}, in General"), "Settings to find it")
        self.pointer("key return")
        time.sleep(0.8)  # The page scrolls to it.
        self.click("Choose…")
        self.wait(lambda: self.drawn(TITLE), "the sheet")
        time.sleep(0.5)

    def test_the_spaces_picked_come_as_they_are(self) -> None:
        self.open_sheet()
        self.click("Bring Both Spaces")
        tabs = self.wait(lambda: len(t := self.tabs()) >= 7 and t, "the tabs to arrive")
        self.wait(lambda: self.drawn("Space Personal"), "the first of them to show")
        self.assertTrue(tabs["Mail"]["pinned"], "a favourite")
        self.assertTrue(tabs["Kyoto"]["group"] and tabs["Kyoto"]["group"] == tabs["Oslo"]["group"])
        self.assertFalse(tabs["Recipes"].get("group"))
        self.assertEqual(tabs["Kyoto"]["space"], tabs["Harbour"]["space"])
        self.assertNotEqual(tabs["Harbour"]["space"], tabs["Board"]["space"])
        groups = {group["title"]: group for group in self.browser.snapshot()["groups"]}
        self.assertTrue(groups["Trips"]["collapsed"], "a folder arrives closed")
        # None but the one shown has asked its site for anything.
        self.assertFalse(self.server.requested("/icon-page?name=Kyoto"))
        self.assertFalse(self.server.requested("/icon-page?name=Board"))


del WindowKeysCase

if __name__ == "__main__":
    unittest.main()
