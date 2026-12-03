// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_suggestion_order.h"

#include <string>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"

namespace modal_browser {
namespace {

using Source = SuggestionCandidate::Source;

SuggestionCandidate Search(const std::u16string& text) {
  return {.source = Source::kSearch,
          .url = GURL("https://www.google.com/search?q=" +
                      std::string(text.begin(), text.end())),
          .title = text};
}

SuggestionCandidate Page(const std::string& url,
                         const std::u16string& title,
                         int visits,
                         double days = 1) {
  return {.source = Source::kPage,
          .url = GURL(url),
          .title = title,
          .visits = visits,
          .days_since_visit = visits ? days : -1};
}

SuggestionCandidate Site(const std::string& url, const std::u16string& title) {
  return {.source = Source::kEngineSite, .url = GURL(url), .title = title};
}

// What was typed, then Chromium's matches; the first is the search for the
// text, which is Chromium's default.
SuggestionOrderInput Typed(const std::u16string& text,
                           std::vector<SuggestionCandidate> rest) {
  SuggestionOrderInput input;
  input.text = text;
  input.candidates.push_back(Search(text));
  input.typed_search = 0;
  for (auto& c : rest) {
    input.candidates.push_back(std::move(c));
  }
  return input;
}

std::vector<std::string> Destinations(
    const std::vector<OrderedSuggestion>& rows) {
  std::vector<std::string> out;
  for (const auto& row : rows) {
    out.push_back(row.destination.spec());
  }
  return out;
}

// The list from the report: "netfli" brought six searches first and the
// site last, and Enter searched for "netfli".
std::vector<SuggestionCandidate> NetflixSearches() {
  return {Search(u"netflix login"),
          Search(u"netflix download"),
          Search(u"netflix app"),
          Search(u"netflix south africa"),
          Search(u"netflix packages"),
          Search(u"netflix"),
          Site("https://www.netflix.com/",
               u"Netflix - Watch TV Shows Online, Watch Movies Online")};
}

TEST(MerlinSuggestionOrderTest, VisitedSiteCompletesTheFieldAndOpensOnEnter) {
  auto rest = NetflixSearches();
  rest.push_back(Page("https://www.netflix.com/browse", u"Home - Netflix", 40));
  const auto rows = OrderSuggestions(Typed(u"netfli", rest));

  ASSERT_GE(rows.size(), 3u);
  EXPECT_EQ(rows[0].destination, GURL("https://www.netflix.com/"));
  EXPECT_EQ(rows[0].inline_completion, u"x.com");
  EXPECT_TRUE(rows[0].is_default);
  // Then the search for what was typed, then the visited page.
  EXPECT_EQ(rows[1].candidate, 0u);
  EXPECT_FALSE(rows[1].is_default);
  EXPECT_EQ(rows[2].destination, GURL("https://www.netflix.com/browse"));
  // The site row and the completed home page are one row, with its title.
  EXPECT_EQ(rows[0].candidate, rest.size() - 1u);
  int home = 0;
  for (const auto& row : rows) {
    home += row.destination == GURL("https://www.netflix.com/");
  }
  EXPECT_EQ(home, 1);
  EXPECT_LE(rows.size(), 8u);
}

TEST(MerlinSuggestionOrderTest, EngineSiteComesRightAfterTheSearch) {
  const auto rows = OrderSuggestions(Typed(u"netfli", NetflixSearches()));

  // Never visited: nothing completes, Enter searches, and the site the
  // engine suggests is the next row rather than the last.
  EXPECT_EQ(Destinations(rows),
            (std::vector<std::string>{
                "https://www.google.com/search?q=netfli",
                "https://www.netflix.com/",
                "https://www.google.com/search?q=netflix%20login",
                "https://www.google.com/search?q=netflix%20download",
                "https://www.google.com/search?q=netflix%20app",
                "https://www.google.com/search?q=netflix%20south%20africa",
            }));
  EXPECT_TRUE(rows[0].is_default);
  EXPECT_TRUE(rows[0].inline_completion.empty());
}

TEST(MerlinSuggestionOrderTest, CompletionKeepsWhatWasTyped) {
  const auto rows = OrderSuggestions(
      Typed(u"https://YouTu",
            {Page("https://www.youtube.com/watch?v=1", u"A video", 3)}));
  ASSERT_FALSE(rows.empty());
  EXPECT_EQ(rows[0].destination, GURL("https://www.youtube.com/"));
  EXPECT_EQ(rows[0].inline_completion, u"be.com");
}

TEST(MerlinSuggestionOrderTest, TheMoreVisitedSiteCompletes) {
  const auto rows = OrderSuggestions(
      Typed(u"git", {Page("https://gitlab.com/x", u"x", 1, 20),
                     Page("https://github.com/kylian", u"kylian", 300)}));
  ASSERT_FALSE(rows.empty());
  EXPECT_EQ(rows[0].destination, GURL("https://github.com/"));
  EXPECT_EQ(rows[0].inline_completion, u"hub.com");
  EXPECT_EQ(rows[2].destination, GURL("https://github.com/kylian"));
  EXPECT_EQ(rows[3].destination, GURL("https://gitlab.com/x"));
}

TEST(MerlinSuggestionOrderTest, PathCompletesOnceASlashIsTyped) {
  const auto rows = OrderSuggestions(
      Typed(u"github.com/ky", {Page("https://github.com/kylian", u"k", 5)}));
  ASSERT_FALSE(rows.empty());
  EXPECT_EQ(rows[0].destination, GURL("https://github.com/kylian"));
  EXPECT_EQ(rows[0].inline_completion, u"lian");
}

TEST(MerlinSuggestionOrderTest, NothingCompletesWhileDeletingOrAfterASpace) {
  const auto pages = std::vector<SuggestionCandidate>{
      Page("https://www.netflix.com/browse", u"Home - Netflix", 40)};
  auto deleting = Typed(u"netfli", pages);
  deleting.prevent_inline = true;
  for (const auto& input : {deleting, Typed(u"netfli ", pages)}) {
    const auto rows = OrderSuggestions(input);
    ASSERT_FALSE(rows.empty());
    EXPECT_TRUE(rows[0].inline_completion.empty());
    // A strong match is not opened unless the text is the page itself.
    EXPECT_EQ(rows[0].candidate, 0u);
  }
}

TEST(MerlinSuggestionOrderTest, StrongTitleMatchOpensOnEnter) {
  // "inbox" is no host, but a page's title starts with it.
  const auto rows = OrderSuggestions(
      Typed(u"inbox", {Page("https://mail.google.com/mail/u/0/#inbox",
                            u"Inbox (643) - mail", 200)}));
  ASSERT_EQ(rows.size(), 2u);
  EXPECT_EQ(rows[0].destination,
            GURL("https://mail.google.com/mail/u/0/#inbox"));
  EXPECT_TRUE(rows[0].is_default);
  EXPECT_TRUE(rows[0].inline_completion.empty());
  EXPECT_EQ(rows[1].candidate, 0u);
}

TEST(MerlinSuggestionOrderTest, WeakMatchLeavesEnterSearching) {
  // Found in the middle of the address only: 30, below the bar of 40.
  const auto rows = OrderSuggestions(
      Typed(u"ample", {Page("https://www.example.com/", u"Site", 5)}));
  ASSERT_EQ(rows.size(), 2u);
  EXPECT_EQ(rows[0].candidate, 0u);
  EXPECT_EQ(rows[1].destination, GURL("https://www.example.com/"));
}

TEST(MerlinSuggestionOrderTest, TypedAddressOpensAsChromiumResolvedIt) {
  SuggestionOrderInput input;
  input.text = u"netflix.com";
  input.candidates = {
      {.source = Source::kAddress, .url = GURL("https://netflix.com/")},
      Search(u"netflix.com")};
  input.address_default = 0;
  input.typed_search = 1;
  const auto rows = OrderSuggestions(input);
  ASSERT_EQ(rows.size(), 2u);
  EXPECT_EQ(rows[0].destination, GURL("https://netflix.com/"));
  EXPECT_TRUE(rows[0].is_default);
  EXPECT_EQ(rows[1].candidate, 1u);
}

TEST(MerlinSuggestionOrderTest, EnterSwitchesToAnOpenTabOfTheSite) {
  auto tab = Page("https://www.netflix.com/", u"Netflix", 10);
  tab.open_tab = true;
  const auto rows = OrderSuggestions(Typed(u"netf", {tab}));
  ASSERT_FALSE(rows.empty());
  EXPECT_EQ(rows[0].candidate, 1u);
  EXPECT_EQ(rows[0].inline_completion, u"lix.com");
}

TEST(MerlinSuggestionOrderTest, ThePageShownRanksLast) {
  auto shown = Page("https://news.example.com/", u"News", 100);
  shown.current = true;
  const auto rows = OrderSuggestions(
      Typed(u"news", {shown, Page("https://news.other.org/", u"News", 2)}));
  ASSERT_GE(rows.size(), 3u);
  EXPECT_EQ(rows[0].destination, GURL("https://news.other.org/"));
}

TEST(MerlinSuggestionOrderTest, PagesBelowTheEngineWaitForIt) {
  std::vector<SuggestionCandidate> rest;
  for (int i = 0; i < 6; ++i) {
    rest.push_back(Page("https://example.com/" + std::to_string(i),
                        u"Example page", 6 - i));
  }
  auto input = Typed(u"example page", rest);
  input.engine_pending = true;
  // The best page (a title match opens on Enter), the search and two more
  // leading pages; the other three wait.
  EXPECT_EQ(OrderSuggestions(input).size(), 4u);
  input.engine_pending = false;
  EXPECT_EQ(OrderSuggestions(input).size(), 7u);
}

TEST(MerlinSuggestionOrderTest, AtMostFourEngineSearchesAndTwoSites) {
  auto rest = NetflixSearches();
  rest.push_back(Site("https://help.netflix.com/", u"Help"));
  rest.push_back(Site("https://jobs.netflix.com/", u"Jobs"));
  int searches = 0;
  int sites = 0;
  const auto input = Typed(u"netfli", rest);
  for (const auto& row : OrderSuggestions(input)) {
    const auto source = input.candidates[*row.candidate].source;
    searches += source == Source::kSearch && row.candidate != 0u;
    sites += source == Source::kEngineSite;
  }
  EXPECT_EQ(searches, 4);
  EXPECT_EQ(sites, 2);
}

TEST(MerlinSuggestionOrderTest, QuestionMarkAsksForSearchesOnly) {
  auto rest = NetflixSearches();
  rest.push_back(Page("https://www.netflix.com/browse", u"Netflix", 40));
  const auto input = Typed(u"?netflix", rest);
  const auto rows = OrderSuggestions(input);
  ASSERT_FALSE(rows.empty());
  EXPECT_EQ(rows[0].candidate, 0u);
  EXPECT_TRUE(rows[0].is_default);
  for (const auto& row : rows) {
    EXPECT_EQ(input.candidates[*row.candidate].source, Source::kSearch);
  }
}

TEST(MerlinSuggestionOrderTest, NothingForEmptyText) {
  EXPECT_TRUE(OrderSuggestions(Typed(u"  ", {})).empty());
}

TEST(MerlinSuggestionOrderTest, ShownAddress) {
  EXPECT_EQ(ShownAddress(GURL("https://www.netflix.com/")), u"netflix.com");
  EXPECT_EQ(ShownAddress(GURL("http://user:pw@Example.com:8080/a?b#c")),
            u"example.com:8080/a?b#c");
  EXPECT_EQ(ShownAddress(GURL("https://www.xn--bcher-kva.ch/")), u"bücher.ch");
}

}  // namespace
}  // namespace modal_browser
