// A person's own block rules, the lists they added by address, and what
// they hid on each site.
#ifndef CHROME_BROWSER_MERLIN_ADBLOCK_OWN_RULES_H_
#define CHROME_BROWSER_MERLIN_ADBLOCK_OWN_RULES_H_

#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/files/file_path.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"
#include "base/values.h"
#include "chrome/browser/merlin_adblock/evaluator.h"
#include "url/gurl.h"

class PrefService;
class Profile;
namespace network {
class SimpleURLLoader;
}
namespace user_prefs {
class PrefRegistrySyncable;
}

namespace merlin_adblock {

// One rule a string, as typed, in uBlock Origin's format.
inline constexpr char kRulesPref[] = "merlin.adblock.rules";
// The lists added by address: {url, title, rules, updated, error}.
inline constexpr char kOwnListsPref[] = "merlin.adblock.own_lists";
// What is hidden where: {site: [{selector, label}]}.
inline constexpr char kHiddenPref[] = "merlin.adblock.hidden";

void RegisterOwnRulePrefs(user_prefs::PrefRegistrySyncable* registry);

// Why `rule` can't be used, in the rule engine's words; empty when it can.
std::string RuleProblem(std::string_view rule);
// False when a rule is too long or there are too many.
bool SetRules(PrefService* prefs, const base::ListValue& rules);

// -- Hidden on a page ---------------------------------------------------------

struct HiddenBlock {
  std::string selector;
  // What it is called in lists: its heading, or what kind of thing it is.
  std::string label;
};
// The site hidden blocks are kept for: the page's host, without "www.".
// Empty for anything but a web page.
std::string HiddenSite(const GURL& page);
std::vector<HiddenBlock> HiddenOn(const PrefService* prefs,
                                  std::string_view site);
// The selectors to hide in `page`'s main document.
std::vector<std::string> HiddenSelectors(const PrefService* prefs,
                                         const GURL& page);
bool AddHidden(PrefService* prefs, std::string_view site, HiddenBlock block);
// Replaces everything hidden on `site`, to start over or to undo that. False
// when one of them can't be used; the ones before it are kept.
bool SetHidden(PrefService* prefs,
               std::string_view site,
               std::vector<HiddenBlock> blocks);
bool RemoveHidden(PrefService* prefs,
                  std::string_view site,
                  std::string_view selector);

// -- The rules, for the matcher -----------------------------------------------

// What a rebuild needs, read on the UI thread.
struct OwnRules {
  static OwnRules Read(const PrefService* prefs, const base::FilePath& folder);
  bool empty() const { return rules.empty() && files.empty(); }
  // Compiles them beside `bundle`'s lists. They are an engine of their own,
  // asked first: a rule that can't work never costs the lists, and an
  // exception of yours beats every list. Off the UI thread.
  void AddTo(Bundle* bundle) const;

  std::string rules;
  std::vector<base::FilePath> files;
};

// Downloads the added lists, and again once a day while lists update
// themselves. Normal profiles only; private windows use what is on disk.
class OwnLists {
 public:
  explicit OwnLists(Profile* profile);
  OwnLists(const OwnLists&) = delete;
  OwnLists& operator=(const OwnLists&) = delete;
  ~OwnLists();

  // Downloads and checks `address`, then keeps it. `done` gets an error to
  // show, or empty.
  void Add(const std::string& address,
           base::OnceCallback<void(std::string error)> done);
  bool Remove(const std::string& address);
  // Downloads them all again.
  void Refresh();

 private:
  struct Download;
  void Fetch(const GURL& url,
             bool adding,
             base::OnceCallback<void(std::string error)> done);
  void Fetched(Download* download, std::optional<std::string> body);
  void Checked(GURL url,
               bool adding,
               base::OnceCallback<void(std::string)> done,
               std::optional<base::DictValue> entry);
  void Schedule();
  void RefreshDue(bool all);

  const raw_ptr<Profile> profile_;
  std::vector<std::unique_ptr<Download>> downloads_;
  base::OneShotTimer timer_;
  base::WeakPtrFactory<OwnLists> weak_factory_{this};
};

}  // namespace merlin_adblock
#endif  // CHROME_BROWSER_MERLIN_ADBLOCK_OWN_RULES_H_
