"""Merlin's lean defaults, read from the running browser (M30).

Chromium's own pages report what the browser process holds:
chrome://prefs-internals/<name> a profile preference's value (the default
unless someone changed it), chrome://local-state the browser-wide ones, and
chrome://version the command line the feature list was built from, to which
Merlin adds its --disable-features. Hidden pages Chromium would keep loaded
(Tab Search, a prewarmed search page) would be DevTools targets.

A second instance with --modal-browser-upstream-defaults shows that the
checks see Merlin's changes, not values these Chromium pages always show.
"""

from __future__ import annotations

import json
import time
import unittest

from merlin_e2e import MerlinTestCase

FEATURE_PARAMS = {
    "ReclaimOldPrepaintTiles": "reclaim_delay_s/7",
    "V8Flag_gc_memory_reducer_start_delay_ms": "V8FlagParam/12000",
}

ENABLED_FEATURES = {
    *FEATURE_PARAMS,
    "CRLSetCompactSerials",
    "Canvas2DReclaimUnusedResources",
    "DeferSpeculativeRFHCreation",
    "HarfBuzzZeroCopyFontTable",
    "KillSpareRenderOnMemoryPressure",
    "MemorySaverMemoryCoordinatorPolicy",
    "MerlinCardSizedPreviews",
    "MerlinCoalesceBackgroundReclaim",
    "MerlinCompactWorkerStrings",
    "MerlinDelayWebGLTrim",
    "MerlinEarlyAddressIntent",
    "MerlinIdleOverlayRelease",
    "MerlinIdleWebGPUImages",
    "MerlinInactiveResourceBudget",
    "MerlinLazyVizBuffers",
    "MerlinNativeIdentifiers",
    "MerlinReadOnlyFontTables",
    "MerlinReuseSelectorSheets",
    "MerlinReuseTabPreviews",
    "MerlinSavedFramePolicy",
    "MerlinWarmAddressSpare",
    "SpareRPHUseCriticalMemoryPressure",
    "WebGLDeleteBuffersInBackground",
    "WebGLDiscardBackBuffer",
}

# Features Merlin turns off at run time (merlin_process_policy.h).
DISABLED_FEATURES = ["Glic", "ApiGlicPrivate", "LensOverlay", "LensStandalone", "Compose",
                     "MediaRouter", "AIPromptAPI", "AISummarizationAPI", "AIWriterAPI",
                     "AIRewriterAPI", "AIProofreadingAPI", "MacAppCodeSignClone"]


class DefaultsCase(MerlinTestCase):
    # chrome://local-state is one of Chromium's debug pages, off until this
    # (chrome://chrome-urls' switch) is on; the profile is the test's own.
    local_state = {"internal_only_uis_enabled": True}

    def read_page(self, url: str, ready: str = "document.body && document.body.innerText.trim()") -> str:
        """Loads a Chromium page in the active tab and returns its text once `ready` holds."""
        session = self.browser.active_session()
        self.browser.cdp.call("Page.navigate", {"url": url}, session)
        return self.wait(lambda: self.browser.eval(f"location.href === {json.dumps(url)} && ({ready})", session)
                         and self.browser.eval("document.body.innerText", session), f"{url} to load")

    def profile_pref(self, name: str):
        return json.loads(self.read_page(f"chrome://prefs-internals/{name}"))

    def read_local_state(self) -> dict:
        # The page asks the browser for the JSON and writes it into a <pre>.
        self.read_page("chrome://local-state/",
                       "document.getElementById('content')?.textContent.trim().startsWith('{')")
        return json.loads(self.browser.eval("document.getElementById('content').textContent"))

    def local_pref(self, state: dict, name: str):
        node = state
        for part in name.split("."):
            node = node[part]
        return node["value"]

    def command_line(self) -> str:
        return self.read_page("chrome://version/", "document.getElementById('command_line')?.textContent")

    def feature_entries(self, switch: str) -> list[str]:
        line = self.browser.eval("document.getElementById('command_line').textContent")
        # Chromium preserves the launcher's original argv when it appends a
        # combined list. GetSwitchValueASCII reads the last occurrence.
        for part in reversed(line.split()):
            if part.startswith(f"--{switch}-features="):
                return part.split("=", 1)[1].strip('"').split(",")
        return []

    def features(self, switch: str) -> set[str]:
        return {entry.partition(":")[0].partition("<")[0] for entry in self.feature_entries(switch)}

    def variations(self) -> str:
        self.read_page("chrome://version/?show-variations-cmd",
                       "document.getElementById('variations-cmd')?.textContent.includes('--')")
        return self.browser.eval("document.getElementById('variations-cmd').textContent")

    def hidden_page_urls(self) -> list[str]:
        return [t["url"] for t in self.browser.cdp.targets()]


class LeanDefaultsTest(DefaultsCase):
    def test_profile_preferences(self) -> None:
        # New tabs are blank (the shell draws its start page over them), the
        # address field has no AI Mode entry, and Ctrl-Tab goes to the tab used last.
        self.assertEqual(self.profile_pref("newtab_page_location_override"), "about:blank")
        self.assertEqual(self.profile_pref("omnibox.ai_mode_settings"), 1)
        self.assertIs(self.profile_pref("browser.ctrl_tab_mru"), True)

    def test_browser_wide_preferences(self) -> None:
        state = self.read_local_state()
        # Memory Saver on (kEnabled), no on-device AI model download (kDisallowed),
        # and no running on after the last window closes.
        self.assertEqual(self.local_pref(state, "performance_tuning.high_efficiency_mode.state"), 2)
        self.assertEqual(self.local_pref(state, "optimization_guide.gen_ai_local_foundational_model_settings"), 1)
        self.assertIs(self.local_pref(state, "background_mode.enabled"), False)

    def test_gemini_lens_cast_and_ai_apis_are_off(self) -> None:
        self.command_line()
        missing = set(DISABLED_FEATURES) - self.features("disable")
        self.assertFalse(missing, f"features left on: {sorted(missing)}")
        # Pages can't reach the built-in AI APIs.
        self.browser.open("/page")
        self.assertEqual(self.browser.eval(
            "['LanguageModel', 'Summarizer', 'Writer', 'Rewriter', 'Proofreader'].filter(n => n in self)"), [])

    def test_cache_policy(self) -> None:
        self.command_line()
        self.assertFalse(ENABLED_FEATURES - self.features("enable"))

    def test_no_field_trials(self) -> None:
        # Chromium gives command-line parameters local study names. Verify
        # the exact names and values alongside its two seedless defaults.
        line = self.variations()
        self.assertTrue(self.browser.eval("document.getElementById('variations-seed-section').hidden"),
                        "a variations seed")
        self.assertIn("--disable-field-trial-config", line.split())
        forced = next((p for p in line.split() if p.startswith("--force-fieldtrials=")), "")
        trials = [t for t in forced.split("=", 1)[-1].strip('"').split("/")[::2] if t]
        expected = ["ClientIdBackupCorrectnessFix", "UkmSamplingRate"]
        expected.extend("*Study" + name for name in FEATURE_PARAMS)
        self.assertCountEqual(trials, expected, line)
        self.assertIn("ClientIdBackupCorrectnessFix/Default/", forced, line)
        params = next(p for p in line.split() if p.startswith("--force-fieldtrial-params="))
        groups = params.split("=", 1)[1].strip('"').split(",")
        for name, value in FEATURE_PARAMS.items():
            self.assertIn(f"*Study{name}/Group{name}/", forced, line)
            self.assertIn(f"Study{name}.Group{name}:{value}", groups, line)

    def test_no_hidden_search_or_tab_search_pages(self) -> None:
        # Switching tabs is what makes Chromium prewarm a search page.
        self.browser.command("tabnew")
        self.press("J")
        self.press("K")
        time.sleep(1)
        urls = self.hidden_page_urls()
        self.assertFalse([u for u in urls if "tab-search.top-chrome" in u], urls)
        self.assertFalse([u for u in urls if "/search/warmup" in u], urls)


class CachePolicyOverrideTest(DefaultsCase):
    extra_args = ["--disable-features=" + ",".join(sorted(ENABLED_FEATURES))]

    def test_explicit_opt_out(self) -> None:
        self.command_line()
        self.assertFalse(ENABLED_FEATURES - self.features("disable"))
        self.assertFalse(ENABLED_FEATURES & self.features("enable"))


class FeatureParameterOverrideTest(DefaultsCase):
    extra_args = ["--enable-features=ReclaimOldPrepaintTiles:reclaim_delay_s/29",
                  "--disable-features=V8Flag_gc_memory_reducer_start_delay_ms"]

    def test_explicit_parameter_wins_once(self) -> None:
        self.command_line()
        entries = self.feature_entries("enable")
        self.assertEqual([e for e in entries if e.startswith("ReclaimOldPrepaintTiles")],
                         ["ReclaimOldPrepaintTiles:reclaim_delay_s/29"])
        self.assertNotIn("V8Flag_gc_memory_reducer_start_delay_ms", self.features("enable"))
        self.assertIn("V8Flag_gc_memory_reducer_start_delay_ms", self.features("disable"))
        line = self.variations()
        self.assertIn("StudyReclaimOldPrepaintTiles.GroupReclaimOldPrepaintTiles:reclaim_delay_s/29", line)
        self.assertNotIn("reclaim_delay_s/7", line)
        self.assertNotIn("StudyV8Flag_gc_memory_reducer_start_delay_ms", line)


class UpstreamDefaultsTest(DefaultsCase):
    """--modal-browser-upstream-defaults gives Chromium's own defaults back."""

    extra_args = ["--modal-browser-upstream-defaults"]

    def test_chromium_defaults_return(self) -> None:
        self.command_line()
        self.assertFalse(set(DISABLED_FEATURES) & self.features("disable"))
        self.assertFalse(ENABLED_FEATURES & self.features("enable"))


if __name__ == "__main__":
    unittest.main()
