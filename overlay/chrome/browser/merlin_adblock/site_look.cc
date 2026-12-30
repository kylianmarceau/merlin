#include "chrome/browser/merlin_adblock/site_look.h"

#include <algorithm>
#include <array>
#include <utility>

#include "base/strings/strcat.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "chrome/browser/merlin_adblock/service.h"
#include "components/pref_registry/pref_registry_syncable.h"
#include "components/prefs/pref_service.h"
#include "components/prefs/scoped_user_pref_update.h"
#include "content/public/browser/web_contents.h"

namespace merlin_adblock {
namespace {

constexpr int kMinAmount = 5;
constexpr int kMaxAmount = 100;
constexpr int kMinSize = 50;
constexpr int kMaxSize = 200;
constexpr size_t kMaxFontBytes = 128;
constexpr size_t kMaxSites = 2000;

bool ColourWorks(std::string_view colour) {
  return colour.size() == 7 && colour[0] == '#' &&
         std::ranges::all_of(colour.substr(1), base::IsHexDigit<char>);
}

// It goes into a rule in quotes: nothing in it may end them.
bool FontWorks(std::string_view font) {
  return font.size() <= kMaxFontBytes && base::IsStringUTF8(font) &&
         font.find_first_of("\"\\{};<>\r\n") == std::string_view::npos;
}

// The families CSS asks for. The first three are the system's own designs,
// which only a person's style can name (font_cache_mac.mm).
std::string Families(std::string_view font) {
  if (font == "system") {
    return "system-ui,sans-serif";
  }
  if (font == "rounded") {
    return "\"-merlin-rounded\",system-ui,sans-serif";
  }
  if (font == "serif") {
    return "\"-merlin-serif\",Georgia,serif";
  }
  if (font == "mono") {
    return "\"-merlin-mono\",Menlo,monospace";
  }
  return base::StrCat({"\"", font, "\",system-ui,sans-serif"});
}

std::array<int, 3> Channels(std::string_view colour) {
  std::array<int, 3> channels = {0, 0, 0};
  for (size_t i = 0; i < channels.size(); ++i) {
    base::HexStringToInt(colour.substr(1 + i * 2, 2), &channels[i]);
  }
  return channels;
}

SiteLook Read(const base::DictValue& entry) {
  SiteLook look;
  look.on = !entry.FindBool("off").value_or(false);
  look.dark = entry.FindBool("dark").value_or(false);
  if (const std::string* colour = entry.FindString("colour");
      colour && ColourWorks(*colour)) {
    look.colour = *colour;
  }
  look.amount = std::clamp(entry.FindInt("amount").value_or(look.amount),
                           kMinAmount, kMaxAmount);
  if (const std::string* font = entry.FindString("font");
      font && FontWorks(*font)) {
    look.font = *font;
  }
  look.size =
      std::clamp(entry.FindInt("size").value_or(look.size), kMinSize, kMaxSize);
  return look;
}

}  // namespace

void RegisterSiteLookPrefs(user_prefs::PrefRegistrySyncable* registry) {
  registry->RegisterDictionaryPref(kLooksPref);
}

SiteLook LookOf(const PrefService* prefs, std::string_view site) {
  const auto* entry =
      site.empty() ? nullptr : prefs->GetDict(kLooksPref).FindDict(site);
  return entry ? Read(*entry) : SiteLook();
}

base::DictValue LookValue(const SiteLook& look) {
  const SiteLook own;
  base::DictValue entry;
  if (!look.on) {
    entry.Set("off", true);
  }
  if (look.dark) {
    entry.Set("dark", true);
  }
  if (!look.colour.empty()) {
    entry.Set("colour", look.colour);
  }
  if (look.amount != own.amount) {
    entry.Set("amount", look.amount);
  }
  if (!look.font.empty()) {
    entry.Set("font", look.font);
  }
  if (look.size != own.size) {
    entry.Set("size", look.size);
  }
  return entry;
}

bool SetLook(PrefService* prefs,
             std::string_view site,
             const base::DictValue& look) {
  const std::string* colour = look.FindString("colour");
  const std::string* font = look.FindString("font");
  if (site.empty() || (colour && !colour->empty() && !ColourWorks(*colour)) ||
      (font && !FontWorks(*font))) {
    return false;
  }
  const SiteLook wanted = Read(look);
  ScopedDictPrefUpdate update(prefs, kLooksPref);
  if (wanted.plain()) {
    update->Remove(site);
    return true;
  }
  if (!update->contains(site) && update->size() >= kMaxSites) {
    return false;
  }
  update->Set(site, LookValue(wanted));
  return true;
}

void TurnOnLook(PrefService* prefs, std::string_view site) {
  SiteLook look = LookOf(prefs, site);
  if (!look.on) {
    look.on = true;
    SetLook(prefs, site, LookValue(look));
  }
}

std::string LookCss(const SiteLook& look) {
  std::string css;
  if (!look.on) {
    return css;
  }
  if (!look.font.empty()) {
    // Icons are often letters in a font of their own, and code reads best in
    // its own: both keep theirs, unless a font for code is what was chosen.
    // `*` leaves ::before and ::after alone, where most icons are drawn.
    std::string keep =
        ":not(i,svg *,[class*=\"icon\" i],[class*=\"glyph\" i],"
        "[class*=\"material\" i],[class*=\"symbol\" i],[class^=\"fa-\"],"
        "[class*=\" fa-\"],.fa,.fas,.far,.fab,.katex *,mjx-container *,math *";
    if (look.font != "mono") {
      keep += ",code,kbd,samp,pre,tt,code *,kbd *,samp *,pre *,tt *,"
              ".monaco-editor *,.cm-editor *,.CodeMirror *";
    }
    css += base::StrCat({"*", keep, "){font-family:", Families(look.font),
                         " !important;}\n"});
  }
  if (!look.colour.empty()) {
    // Laid over the whole page: light pages multiply by it, dark ones are lit
    // by a deep shade of it, so text keeps its contrast on both.
    auto channels = Channels(look.colour);
    if (look.dark) {
      for (int& channel : channels) {
        channel /= 5;
      }
    }
    css += base::StrCat(
        {"html::after{content:\"\" !important;display:block !important;"
         "position:fixed !important;inset:0 !important;width:auto !important;"
         "height:auto !important;margin:0 !important;padding:0 !important;"
         "border:0 !important;transform:none !important;"
         "pointer-events:none !important;z-index:2147483647 !important;"
         "color-scheme:only light !important;background:rgb(",
         base::NumberToString(channels[0]), " ",
         base::NumberToString(channels[1]), " ",
         base::NumberToString(channels[2]), ") !important;opacity:",
         base::NumberToString(look.amount), "% !important;mix-blend-mode:",
         look.dark ? "screen" : "multiply", " !important;}\n",
         // What the blend mixes with, on a page that sets no background.
         "html{isolation:isolate !important;}\n",
         "@media print{html::after{display:none !important;}}\n"});
  }
  return css;
}

bool WantsDarkPage(content::WebContents* contents) {
  auto* service =
      contents ? Service::Get(contents->GetBrowserContext()) : nullptr;
  return service && service->LookFor(contents->GetLastCommittedURL()).dark;
}

}  // namespace merlin_adblock
