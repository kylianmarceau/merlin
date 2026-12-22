// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_process_policy.h"

#include <string>
#include <string_view>

#include "base/base_switches.h"
#include "base/command_line.h"
#include "base/containers/flat_set.h"
#include "base/feature_list.h"
#include "base/strings/strcat.h"
#include "base/strings/string_split.h"

namespace modal_browser {

namespace {

constexpr const char* kMerlinEnabledFeatures[] = {
    // Keep the installed CRLSet serials in Chromium's compact representation.
    // The component, update schedule and verification rules stay the same.
    "CRLSetCompactSerials",
    // Keep Core Text tables read-only in both Blink and the browser UI.
    "MerlinReadOnlyFontTables",
    "HarfBuzzZeroCopyFontTable",
    // Keep the main document cache full-sized. Most workers only intern
    // a small set of names but would each reserve the entire cache.
    "MerlinCompactWorkerStrings",
    // Let the network start while Chromium prepares the next frame host.
    // Keep the zero-delay task and the usual initial-frame and WebUI checks.
    "DeferSpeculativeRFHCreation",
    // Tie cache budgets to the user's live Memory Saver setting.
    "MemorySaverMemoryCoordinatorPolicy",
    // Let critical pressure discard an unassigned process. The ordinary
    // Memory Saver budget must leave this spare available for the next URL.
    "KillSpareRenderOnMemoryPressure",
    "SpareRPHUseCriticalMemoryPressure",
    // Limit unused scripts, stylesheets and fonts after a background grace period.
    "MerlinInactiveResourceBudget",
    // Age out distant prepaint tiles while preserving the visible region
    // and Chromium's predictive scrolling margin.
    "ReclaimOldPrepaintTiles:reclaim_delay_s/7",
    // Let idle V8 heaps start reducing memory earlier. Keep V8's activity
    // checks and its scheduling of subsequent collections.
    "V8Flag_gc_memory_reducer_start_delay_ms:V8FlagParam/12000",
    // Wait until Viz actually needs a composited primary plane on macOS.
    "MerlinLazyVizBuffers",
    // Let go of large reusable images returned after the last macOS swap.
    "MerlinIdleOverlayRelease",
    // Release spare images after a chart or animation stops. These
    // pools only own images returned by the compositor, never the
    // texture currently displayed or the one being drawn into.
    "Canvas2DReclaimUnusedResources",
    "MerlinIdleWebGPUImages",
    // Keep WebGL attachments through quick switches. After two seconds
    // hidden, release only buffers Blink can restore on demand.
    "WebGLDiscardBackBuffer",
    "WebGLDeleteBuffersInBackground",
    "MerlinDelayWebGLTrim",
    // Reclaim older hidden surfaces under Memory Saver.
    "MerlinSavedFramePolicy",
    // Keep an aggressive PartitionAlloc cleanup off foreground renderers.
    "MerlinCoalesceBackgroundReclaim",
    // The first URL can start an unassigned renderer with a deadline.
    "MerlinWarmAddressSpare",
    "MerlinEarlyAddressIntent",
    // Observe generic cosmetic selectors without a JavaScript world.
    "MerlinNativeIdentifiers",
    // Reuse a parsed selector sheet in compatible same-origin child frames.
    "MerlinReuseSelectorSheets",
    // Keep an identical tab preview without encoding the same JPEG again.
    "MerlinReuseTabPreviews",
    // Fit stills to the Retina switcher card during GPU readback.
    "MerlinCardSizedPreviews",
};

std::string_view FeatureName(std::string_view entry) {
  // Entries look like "Name", "Name<Trial" or "Name:param/value".
  return entry.substr(0, entry.find_first_of("<:"));
}

base::flat_set<std::string> FeatureNames(std::string_view entries) {
  base::flat_set<std::string> names;
  for (std::string_view entry : base::SplitStringPiece(
           entries, ",", base::TRIM_WHITESPACE, base::SPLIT_WANT_NONEMPTY)) {
    names.emplace(FeatureName(entry));
  }
  return names;
}

// Same string as kUpstreamDefaultsSwitch (modal_browser_controller.h); this
// target links into //chrome/browser and cannot depend on the controller.
constexpr char kUpstreamDefaults[] = "modal-browser-upstream-defaults";

bool UpstreamDefaults() {
  return base::CommandLine::ForCurrentProcess()->HasSwitch(kUpstreamDefaults);
}

// Chromium's behaviour comes back with --modal-browser-upstream-defaults or
// when the user enables the feature by name on the command line.
bool UpstreamOrEnabledOnCommandLine(const char* feature) {
  if (UpstreamDefaults()) {
    return true;
  }
  const base::FeatureList* features = base::FeatureList::GetInstance();
  return features && features->IsFeatureOverriddenFromCommandLine(
                         feature, base::FeatureList::OVERRIDE_ENABLE_FEATURE);
}

}  // namespace

bool ShouldPreloadTopChromeWebUI() {
  return UpstreamOrEnabledOnCommandLine("PreloadTopChromeWebUI");
}

bool ShouldPrewarmDefaultSearch() {
  return UpstreamOrEnabledOnCommandLine("Prewarm");
}

bool ShouldShowChromiumPromos() {
  return UpstreamDefaults();
}

void AddMerlinDisabledFeatures(base::CommandLine& command_line) {
  if (command_line.HasSwitch(kUpstreamDefaults)) {
    return;
  }
  std::string enable_list =
      command_line.GetSwitchValueASCII(switches::kEnableFeatures);
  std::string disabled =
      command_line.GetSwitchValueASCII(switches::kDisableFeatures);
  const auto enabled = FeatureNames(enable_list);
  const auto explicitly_disabled = FeatureNames(disabled);
  bool changed = false;
  for (const char* feature : kMerlinEnabledFeatures) {
    const auto name = FeatureName(feature);
    if (!enabled.contains(name) && !explicitly_disabled.contains(name)) {
      base::StrAppend(&enable_list, {enable_list.empty() ? "" : ",", feature});
      changed = true;
    }
  }
  if (changed) {
    command_line.AppendSwitchASCII(switches::kEnableFeatures, enable_list);
  }
  for (const char* feature : kMerlinDisabledFeatures) {
    if (!enabled.contains(feature)) {
      base::StrAppend(&disabled, {disabled.empty() ? "" : ",", feature});
    }
  }
  command_line.AppendSwitchASCII(switches::kDisableFeatures, disabled);
}

}  // namespace modal_browser
