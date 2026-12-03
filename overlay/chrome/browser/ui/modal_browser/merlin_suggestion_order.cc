// Copyright 2026 The modal_browser Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.
//
// Portions adapted from Ardia (https://github.com/ardia-browser/ardia),
// packages/core/src/suggest.ts, pageMatch.ts and pageText.ts,
// Copyright 2026 Mantra Patel, licensed under the Apache License 2.0.

#include "chrome/browser/ui/modal_browser/merlin_suggestion_order.h"

#include <algorithm>
#include <cmath>
#include <set>
#include <string_view>
#include <utility>

#include "base/i18n/case_conversion.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "components/url_formatter/url_formatter.h"
#include "url/url_constants.h"

namespace modal_browser {

namespace {

using Source = SuggestionCandidate::Source;

// Rows of pages right after the search for the text, then with open tabs.
constexpr size_t kLeadingPageRows = 3;
constexpr size_t kLeadingRows = 5;
constexpr size_t kEngineSites = 2;
constexpr size_t kEngineSearches = 4;
// A page this good a match opens on Enter even when nothing completes.
constexpr int kStrongMatch = 40;

bool Contains(std::u16string_view text, std::u16string_view part) {
  return text.find(part) != std::u16string_view::npos;
}

bool IsWord(std::u16string_view text) {
  return !text.empty() && std::ranges::all_of(text, [](char16_t c) {
    return (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9');
  });
}

bool IsSpace(char16_t c) {
  return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' ||
         c == '\v' || c == 0xa0 || c == 0x3000;
}

std::vector<std::u16string> Tokens(std::u16string_view text) {
  std::vector<std::u16string> tokens;
  size_t at = 0;
  while (at < text.size()) {
    while (at < text.size() && IsSpace(text[at])) {
      ++at;
    }
    const size_t start = at;
    while (at < text.size() && !IsSpace(text[at])) {
      ++at;
    }
    if (at > start) {
      tokens.emplace_back(text.substr(start, at - start));
    }
  }
  return tokens;
}

// " the words of a title", split at anything but a-z and 0-9, so a word
// is found as " word".
std::u16string Words(std::u16string_view lower) {
  std::u16string words = u" ";
  bool gap = true;
  for (char16_t c : lower) {
    if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
      words += c;
      gap = false;
    } else if (!gap) {
      words += u' ';
      gap = true;
    }
  }
  return words;
}

std::u16string Lower(std::u16string_view text) {
  return base::i18n::ToLower(text);
}

// What a query is matched as.
struct Query {
  std::u16string q;
  std::vector<std::u16string> tokens;
  // ".q" and "/q", where a match starts a part of the address; none when
  // the query has its own dots or slashes.
  std::optional<std::pair<std::u16string, std::u16string>> segment_starts;
  bool word = false;
  std::u16string needle;
};

Query ParseQuery(std::u16string q, std::vector<std::u16string> tokens) {
  Query query;
  if (q.find_first_of(u"./") == std::u16string::npos) {
    query.segment_starts = std::make_pair(u"." + q, u"/" + q);
  }
  query.word = IsWord(q);
  for (const auto& token : tokens) {
    if (token.size() > query.needle.size()) {
      query.needle = token;
    }
  }
  query.q = std::move(q);
  query.tokens = std::move(tokens);
  return query;
}

// A page as the query is matched against it.
struct PageText {
  std::u16string shown;
  std::u16string shown_lower;
  std::u16string title_lower;
  std::u16string title_words;
  std::u16string host_lower;
};

PageText TextOf(const SuggestionCandidate& c) {
  PageText t;
  t.shown = ShownAddress(c.url);
  t.shown_lower = Lower(t.shown);
  t.title_lower = Lower(c.title);
  t.title_words = Words(t.title_lower);
  t.host_lower = t.shown_lower.substr(0, t.shown_lower.find_first_of(u"/?#"));
  return t;
}

// How well one word matches: the start of the address is best, then the
// start of a part of it ("mail.google.com" for "google"), then the start of
// the title, then anywhere.
int MatchScoreWord(const PageText& t, const Query& query) {
  const std::u16string& q = query.q;
  const size_t si = t.shown_lower.find(q);
  const size_t ti = t.title_lower.find(q);
  if (si == std::u16string::npos && ti == std::u16string::npos) {
    return 0;
  }
  int s = 0;
  if (si == 0) {
    s = 100;
  } else if (si != std::u16string::npos) {
    if (query.segment_starts &&
        (Contains(t.shown_lower, query.segment_starts->first) ||
         Contains(t.shown_lower, query.segment_starts->second))) {
      s = 60;
    } else if (q.size() >= 2) {
      s = 30;
    }
  }
  if (ti == 0) {
    s += 40;
  } else if (q.size() >= 2 ? (ti != std::u16string::npos && ti > 0)
                           : query.word && Contains(t.title_words, u" " + q)) {
    s += 20;
  }
  return s;
}

// Several words: the whole text in the title, else each word somewhere.
int MatchScore(const PageText& t, const Query& query) {
  const std::u16string& q = query.q;
  if (!Contains(t.shown_lower, query.needle) &&
      !Contains(t.title_lower, query.needle)) {
    return 0;
  }
  int s = 0;
  if (std::ranges::any_of(t.shown_lower, IsSpace)) {
    if (t.shown_lower.starts_with(q)) {
      s = 100;
    } else if (query.segment_starts &&
               (Contains(t.shown_lower, query.segment_starts->first) ||
                Contains(t.shown_lower, query.segment_starts->second))) {
      s = 60;
    } else if (Contains(t.shown_lower, q)) {
      s = 30;
    }
  }
  const size_t ti = t.title_lower.find(q);
  if (ti == 0) {
    s += 40;
  } else if (ti != std::u16string::npos) {
    s += 20;
  }
  if (s > 0) {
    return s;
  }
  const std::u16string shown_words = Words(t.shown_lower);
  for (const auto& token : query.tokens) {
    const bool word = IsWord(token);
    if (word && Contains(t.title_words, u" " + token)) {
      s += 15;
    } else if (word && Contains(shown_words, u" " + token)) {
      s += 10;
    } else if (token.size() >= 3 && (Contains(t.title_lower, token) ||
                                     Contains(t.shown_lower, token))) {
      s += 5;
    } else {
      return 0;
    }
  }
  return s;
}

bool IsWeb(const GURL& url) {
  return url.SchemeIsHTTPOrHTTPS() && url.has_host();
}

// The site's home page: scheme, host and port.
GURL OriginOf(const GURL& url) {
  GURL::Replacements home;
  home.ClearUsername();
  home.ClearPassword();
  home.SetPathStr("/");
  home.ClearQuery();
  home.ClearRef();
  return url.ReplaceComponents(home);
}

// Whether the field may complete `q` to this page: its host starts with
// what was typed, or, once a slash is typed, its address does.
bool InlineMatch(const SuggestionCandidate& c,
                 const PageText& t,
                 const std::u16string& q) {
  if (t.host_lower.starts_with(q) && IsWeb(c.url)) {
    return true;
  }
  return Contains(q, u"/") &&
         t.shown.find_first_of(u"?#") == std::u16string::npos &&
         t.shown_lower.starts_with(q);
}

// Where completing to this page goes, and the text the field then shows.
std::pair<std::u16string, GURL> InlineTarget(const SuggestionCandidate& c,
                                             const PageText& t,
                                             const std::u16string& q) {
  if (IsWeb(c.url) && t.host_lower.starts_with(q)) {
    return {t.shown.substr(0, t.host_lower.size()), OriginOf(c.url)};
  }
  return {t.shown, c.url};
}

// The page, and the address as written ("Netflix.com" for "netflix.com"),
// match the typed text exactly.
bool TypedIsPage(const PageText& t, const std::u16string& q) {
  return q == t.shown_lower || q == t.host_lower;
}

// A page and an open tab of the same address are different rows.
std::u16string PageKey(const GURL& url, bool tab) {
  GURL page = url;
  if (!tab && IsWeb(url) && url.path().empty()) {
    GURL::Replacements root;
    root.SetPathStr("/");
    page = url.ReplaceComponents(root);
  }
  std::string spec = page.spec();
  if (tab) {
    // Tabs differ only by their documents, not by where they scrolled to.
    const size_t hash = spec.find('#');
    const bool route =
        hash != std::string::npos &&
        (spec.compare(hash, 2, "#/") == 0 || spec.compare(hash, 3, "#!/") == 0);
    if (hash != std::string::npos && !route) {
      spec.erase(hash);
    }
  }
  return base::UTF8ToUTF16(spec);
}

struct Ranked {
  size_t index;
  int m;
  double s;
};

// The rows in order, without repeats, up to the limit.
class Output {
 public:
  explicit Output(const SuggestionOrderInput& input) : input_(input) {}

  bool Push(OrderedSuggestion row) {
    if (rows_.size() >= input_.limit || !seen_.insert(KeyOf(row)).second) {
      return false;
    }
    rows_.push_back(std::move(row));
    return true;
  }
  void PushCandidate(size_t index) {
    Push({.candidate = index, .destination = input_.candidates[index].url});
  }

  std::vector<OrderedSuggestion> Take() { return std::move(rows_); }

 private:
  std::u16string KeyOf(const OrderedSuggestion& row) const {
    const SuggestionCandidate* c =
        row.candidate ? &input_.candidates[*row.candidate] : nullptr;
    if (c && c->source == Source::kSearch) {
      return u"search:" + base::UTF8ToUTF16(row.destination.spec());
    }
    const bool tab = c && c->open_tab;
    return (tab ? u"tab:" : u"page:") + PageKey(row.destination, tab);
  }

  const SuggestionOrderInput& input_;
  std::vector<OrderedSuggestion> rows_;
  std::set<std::u16string> seen_;
};

}  // namespace

std::u16string ShownAddress(const GURL& url) {
  if (!url.is_valid()) {
    return std::u16string();
  }
  std::u16string shown;
  if (url.has_host()) {
    shown = url_formatter::IDNToUnicode(url.host());
    if (url.has_port()) {
      shown += u":" + base::UTF8ToUTF16(url.port());
    }
    shown += base::UTF8ToUTF16(url.path());
    if (url.has_query()) {
      shown += u"?" + base::UTF8ToUTF16(url.query());
    }
    if (url.has_ref()) {
      shown += u"#" + base::UTF8ToUTF16(url.ref());
    }
  } else {
    const std::string spec = url.spec();
    const size_t authority = spec.find("://");
    shown = base::UTF8ToUTF16(
        authority == std::string::npos ? spec : spec.substr(authority + 3));
  }
  if (base::StartsWith(shown, u"www.", base::CompareCase::INSENSITIVE_ASCII)) {
    shown.erase(0, 4);
  }
  if (shown.ends_with(u'/')) {
    shown.pop_back();
  }
  return shown;
}

std::vector<OrderedSuggestion> OrderSuggestions(
    const SuggestionOrderInput& input) {
  const auto& candidates = input.candidates;
  std::u16string_view raw = input.text;
  std::u16string query(raw);
  base::TrimWhitespace(query, base::TRIM_ALL, &query);
  if (query.empty()) {
    return {};
  }
  Output out(input);
  // Searches the engine suggests, other than for exactly the text.
  auto push_searches = [&](const std::u16string& text) {
    std::set<std::u16string> seen = {Lower(text)};
    size_t pushed = 0;
    for (size_t i = 0; i < candidates.size() && pushed < kEngineSearches; ++i) {
      const SuggestionCandidate& c = candidates[i];
      if (c.source != Source::kSearch || input.typed_search == i) {
        continue;
      }
      std::u16string key = c.title;
      base::TrimWhitespace(key, base::TRIM_ALL, &key);
      if (key.empty() || !seen.insert(Lower(key)).second) {
        continue;
      }
      out.PushCandidate(i);
      ++pushed;
    }
  };
  auto typed_search_row = [&]() -> std::optional<OrderedSuggestion> {
    if (!input.typed_search) {
      return std::nullopt;
    }
    return OrderedSuggestion{
        .candidate = *input.typed_search,
        .destination = candidates[*input.typed_search].url};
  };

  // "?text" asks for searches only.
  if (query.starts_with(u'?')) {
    if (auto search = typed_search_row()) {
      search->is_default = true;
      out.Push(std::move(*search));
    }
    std::u16string text = query.substr(1);
    base::TrimWhitespace(text, base::TRIM_ALL, &text);
    push_searches(text);
    return out.Take();
  }

  std::u16string bare = query;
  for (std::u16string_view scheme : {u"http://", u"https://"}) {
    if (bare.size() > scheme.size() &&
        base::StartsWith(bare, scheme, base::CompareCase::INSENSITIVE_ASCII) &&
        !IsSpace(bare[scheme.size()])) {
      bare.erase(0, scheme.size());
      break;
    }
  }
  const std::u16string q = Lower(bare);
  std::vector<std::u16string> tokens = Tokens(q);
  const bool one_word = tokens.size() == 1;
  const bool no_inline =
      input.prevent_inline ||
      (one_word && raw.size() != query.size() && IsSpace(raw.back()));
  const bool completes = one_word && !no_inline;
  const Query parsed = ParseQuery(q, std::move(tokens));

  std::vector<PageText> texts(candidates.size());
  std::vector<Ranked> ranked;
  std::vector<Ranked> tabs;
  std::optional<Ranked> inline_page;
  for (size_t i = 0; i < candidates.size(); ++i) {
    const SuggestionCandidate& c = candidates[i];
    if (c.source != Source::kPage) {
      continue;
    }
    texts[i] = TextOf(c);
    const int m = one_word ? MatchScoreWord(texts[i], parsed)
                           : MatchScore(texts[i], parsed);
    if (m <= 0) {
      continue;
    }
    double age = 10;
    if (c.days_since_visit >= 0) {
      age = std::min(c.days_since_visit, 30.0);
    }
    const double base = std::log2(1 + std::max(c.visits, 0)) * 8 - age +
                        (c.bookmarked ? 20 : 0);
    const Ranked r = {i, m,
                      m + base + (c.open_tab ? 6 : 0) - (c.current ? 80 : 0)};
    ranked.push_back(r);
    if (c.open_tab) {
      tabs.push_back(r);
    }
    if (completes && c.visits > 0 && (!inline_page || r.s > inline_page->s) &&
        InlineMatch(c, texts[i], q)) {
      inline_page = r;
    }
  }
  std::ranges::stable_sort(
      ranked, [](const Ranked& a, const Ranked& b) { return a.s > b.s; });
  if (ranked.size() > input.limit + 1) {
    ranked.resize(input.limit + 1);
  }
  std::ranges::stable_sort(tabs, [](const Ranked& a, const Ranked& b) {
    return a.m > b.m || (a.m == b.m && a.s > b.s);
  });
  if (tabs.size() > kLeadingRows) {
    tabs.resize(kLeadingRows);
  }

  // The candidate that is the page at `url`, if any is: an open tab of it,
  // where Enter switches, else the page in history, else the site as the
  // engine suggests it, for its title.
  auto known = [&](const GURL& url,
                   bool sites = true) -> std::optional<size_t> {
    const std::u16string key = PageKey(url, false);
    std::optional<size_t> page;
    std::optional<size_t> site;
    for (size_t i = 0; i < candidates.size(); ++i) {
      const SuggestionCandidate& c = candidates[i];
      if (PageKey(c.url, false) != key) {
        continue;
      }
      if (c.source == Source::kPage && c.open_tab) {
        return i;
      }
      if (c.source == Source::kPage) {
        page = page.value_or(i);
      } else if (sites && c.source == Source::kEngineSite) {
        site = site.value_or(i);
      }
    }
    return page ? page : site;
  };

  // 1. What Enter opens.
  std::optional<OrderedSuggestion> first;
  std::u16string completion;
  std::optional<std::pair<std::u16string, GURL>> target;
  if (inline_page) {
    target = InlineTarget(candidates[inline_page->index],
                          texts[inline_page->index], q);
    if (target->first.size() > bare.size()) {
      completion = target->first.substr(bare.size());
    }
  }
  const Ranked* best = ranked.empty() ? nullptr : &ranked.front();
  if (target && !completion.empty()) {
    first = OrderedSuggestion{.candidate = known(target->second),
                              .destination = target->second,
                              .inline_completion = completion};
  } else if (input.address_default) {
    first = OrderedSuggestion{
        .candidate = *input.address_default,
        .destination = candidates[*input.address_default].url,
        .inline_completion = no_inline ? u"" : input.address_completion};
  } else if (best && best->m >= kStrongMatch &&
             (!no_inline || TypedIsPage(texts[best->index], q))) {
    first = OrderedSuggestion{.candidate = best->index,
                              .destination = candidates[best->index].url};
  } else {
    first = typed_search_row();
  }
  if (first) {
    first->is_default = true;
    out.Push(std::move(*first));
  }

  // 2. The search for the text.
  if (auto search = typed_search_row()) {
    out.Push(std::move(*search));
  }

  // 3. The pages that match best, then open tabs as good.
  std::vector<Ranked> lead;
  auto listed = [&](const Ranked& x) {
    return std::ranges::any_of(lead, [&](const Ranked& y) {
      return PageKey(candidates[y.index].url, false) ==
             PageKey(candidates[x.index].url, false);
    });
  };
  for (const Ranked& x : ranked) {
    if (lead.size() >= kLeadingPageRows) {
      break;
    }
    if (!listed(x)) {
      lead.push_back(x);
    }
  }
  const int bar = lead.size() == kLeadingPageRows ? lead.back().m : 0;
  for (const Ranked& t : tabs) {
    if (lead.size() >= kLeadingRows) {
      break;
    }
    if (t.m >= bar && !listed(t)) {
      lead.push_back(t);
    }
  }
  for (const Ranked& x : lead) {
    out.PushCandidate(x.index);
  }

  // 4. Sites the engine suggests.
  size_t sites = 0;
  for (size_t i = 0; i < candidates.size() && sites < kEngineSites; ++i) {
    if (candidates[i].source == Source::kEngineSite) {
      const std::optional<size_t> page = known(candidates[i].url, false);
      out.Push({.candidate = page.value_or(i),
                .destination = candidates[page.value_or(i)].url});
      ++sites;
    }
  }

  // 5. Searches the engine suggests.
  push_searches(query);

  // 6. The rest of the pages, once the engine has answered.
  if (!input.engine_pending) {
    for (const Ranked& x : ranked) {
      if (std::ranges::none_of(
              lead, [&](const Ranked& y) { return y.index == x.index; })) {
        out.PushCandidate(x.index);
      }
    }
  }
  return out.Take();
}

}  // namespace modal_browser
