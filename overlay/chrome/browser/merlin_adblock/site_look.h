// How a person made a site look: a dark page, a colour over it, a font and
// the size of its text. Kept for each site beside what they hid there.
#ifndef CHROME_BROWSER_MERLIN_ADBLOCK_SITE_LOOK_H_
#define CHROME_BROWSER_MERLIN_ADBLOCK_SITE_LOOK_H_

#include <string>
#include <string_view>

#include "base/values.h"

class PrefService;
namespace content {
class WebContents;
}
namespace user_prefs {
class PrefRegistrySyncable;
}

namespace merlin_adblock {

// {site: {off, dark, colour, amount, font, size}}, by HiddenSite's names.
// Only what differs from the site's own is there.
inline constexpr char kLooksPref[] = "merlin.site_looks";

struct SiteLook {
  // Off shows the site as it is, with what was hidden too, and keeps the rest
  // for later.
  bool on = true;
  bool dark = false;
  // "#rrggbb", or empty for the site's own colours.
  std::string colour;
  // How much of the colour, in percent.
  int amount = 60;
  // "system", "rounded", "serif", "mono" or a font's family name. Empty for
  // the site's own.
  std::string font;
  // Its text, in percent of the site's own.
  int size = 100;

  bool operator==(const SiteLook&) const = default;
  // Nothing about it is the person's.
  bool plain() const { return *this == SiteLook(); }
};

void RegisterSiteLookPrefs(user_prefs::PrefRegistrySyncable* registry);
SiteLook LookOf(const PrefService* prefs, std::string_view site);
// Keeps `look` for `site`, or forgets it when it says nothing. False when a
// value can't be used; nothing changes then.
bool SetLook(PrefService* prefs,
             std::string_view site,
             const base::DictValue& look);
// Shows the site's look again after it was switched off.
void TurnOnLook(PrefService* prefs, std::string_view site);
base::DictValue LookValue(const SiteLook& look);
// The style the page gets for its colour and font.
std::string LookCss(const SiteLook& look);
// Whether the page `contents` shows is one the person wants dark.
bool WantsDarkPage(content::WebContents* contents);

}  // namespace merlin_adblock
#endif  // CHROME_BROWSER_MERLIN_ADBLOCK_SITE_LOOK_H_
