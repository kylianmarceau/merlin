// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SUGGESTION_ORDER_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SUGGESTION_ORDER_H_

#include <cstddef>
#include <optional>
#include <string>
#include <vector>

#include "url/gurl.h"

namespace modal_browser {

// What Chromium's address-bar engine found for the text, as the ordering
// below needs it. MerlinSuggestions makes one of each match it shows.
struct SuggestionCandidate {
  enum class Source {
    // A search: for what was typed, a past one, or one the engine suggests.
    kSearch,
    // A site the search engine suggests for the text ("netflix.com").
    kEngineSite,
    // What was typed, opened as an address.
    kAddress,
    // A page from history or bookmarks, which may be open in a tab.
    kPage,
  };
  Source source = Source::kPage;
  GURL url;
  // The page's title, or the search's text.
  std::u16string title;
  // From history: how many times the page was visited, and how many days
  // ago it last was (negative when not known).
  int visits = 0;
  double days_since_visit = -1;
  bool bookmarked = false;
  // Open in another tab: choosing it switches there.
  bool open_tab = false;
  // The page the field's own tab shows, which there is no need to go to.
  bool current = false;
};

struct SuggestionOrderInput {
  // What was typed, as typed (a trailing space prevents completion).
  std::u16string text;
  // Set while the user deletes, so the field does not complete again.
  bool prevent_inline = false;
  std::vector<SuggestionCandidate> candidates;
  // Chromium's own default match when it opens an address rather than
  // searching (what was typed is a URL), and the completion it gives.
  std::optional<size_t> address_default;
  std::u16string address_completion;
  // The search for exactly what was typed.
  std::optional<size_t> typed_search;
  // The search engine has yet to answer. The pages listed below its
  // suggestions wait for it, so rows do not jump down as they arrive.
  bool engine_pending = false;
  size_t limit = 8;
};

struct OrderedSuggestion {
  // The candidate the row shows. Empty for a site's home page that
  // completes the field, when no candidate is that page itself.
  std::optional<size_t> candidate;
  GURL destination;
  // The rest of the text the field completes to ("x.com" after "netfli").
  std::u16string inline_completion;
  // What Enter opens: always the first row, when there is one.
  bool is_default = false;
};

// Orders the rows the way Ardia's command bar does (its
// packages/core/src/suggest.ts, Apache-2.0; see NOTICE):
//
//   1. What Enter opens. The best visited page whose host starts with the
//      text completes the field to that site ("netfli" to netflix.com);
//      otherwise an address that was typed, then a page that clearly
//      matches the text, then the search for the text.
//   2. The search for the text.
//   3. Up to three pages that match best, then open tabs that match as
//      well, five rows in all.
//   4. Up to two sites the search engine suggests.
//   5. Up to four searches the engine suggests.
//   6. The other matching pages, once the engine has answered.
//
// Pages rank by how well the text matches their address and title, how
// often and how lately they were visited, and whether they are bookmarked
// or open in a tab.
std::vector<OrderedSuggestion> OrderSuggestions(
    const SuggestionOrderInput& input);

// The address as the rows match it: no scheme, user name, "www." or
// trailing slash ("netflix.com/browse").
std::u16string ShownAddress(const GURL& url);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_SUGGESTION_ORDER_H_
