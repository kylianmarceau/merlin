// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_DEFERRED_TAB_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_DEFERRED_TAB_H_

#include "content/public/browser/navigation_entry.h"

namespace modal_browser {

// Shared by the session serializer and Chromium's background restore queue.
// Only unopened imports and saved space tabs carry this key. IsRestored()
// becomes false on commit, even if the entry itself is reused.
inline constexpr char kDeferredTabKey[] = "merlin_deferred_tab";

inline bool IsDeferredEntry(content::NavigationEntry* entry) {
  return entry && entry->IsRestored() && entry->GetUserData(kDeferredTabKey);
}

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_DEFERRED_TAB_H_
