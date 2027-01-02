// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_shell_api.h"

#import <AppKit/AppKit.h>
#include <algorithm>
#include <cmath>
#include <array>
#include <string_view>
#include <deque>
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/modal_browser/merlin_space_data.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_window.h"
#include "chrome/browser/ui/modal_browser/merlin_page_identity.h"
#include "chrome/browser/ui/modal_browser/merlin_tab_space.h"
#include "chrome/browser/ui/modal_browser/merlin_tab_splice.h"
#include "base/time/time.h"
#include "base/trace_event/trace_event.h"
#include <cstdlib>
#include <cstring>
#include <map>
#include <set>
#include <utility>
#include <memory>
#include <string>
#include "base/command_line.h"
#include "base/feature_list.h"
#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/logging.h"
#include "base/no_destructor.h"
#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/task/single_thread_task_runner.h"
#include "base/scoped_observation.h"
#include "base/strings/strcat.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/string_util.h"
#include "base/strings/utf_string_conversions.h"
#include "base/uuid.h"
#include "base/values.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/profiles/profile_observer.h"
#include "chrome/browser/first_run/first_run.h"
#include "chrome/browser/media/webrtc/media_capture_devices_dispatcher.h"
#include "chrome/browser/media/webrtc/media_stream_capture_indicator.h"
#include "chrome/common/chrome_isolated_world_ids.h"
#include "chrome/common/chrome_switches.h"
#include "chrome/browser/history/history_service_factory.h"
#include "components/history/core/browser/history_service.h"
#include "components/prefs/scoped_user_pref_update.h"
#include "chrome/browser/autocomplete/autocomplete_classifier_factory.h"
#include "chrome/common/pref_names.h"
#include "chrome/browser/lifetime/browser_shutdown.h"
#include "chrome/browser/performance_manager/policies/discard_eligibility_policy.h"
#include "chrome/browser/resource_coordinator/tab_lifecycle_unit_external.h"
#include "components/performance_manager/public/performance_manager.h"
#include "chrome/browser/sessions/exit_type_service.h"
#include "chrome/browser/sessions/session_restore.h"
#include "chrome/browser/ui/modal_browser/merlin_urls.h"
#include "components/omnibox/browser/autocomplete_classifier.h"
#include "components/omnibox/browser/autocomplete_match.h"
#include "components/prefs/pref_service.h"
#include "components/prefs/pref_change_registrar.h"
#include "components/download/content/public/all_download_item_notifier.h"
#include "content/public/browser/browser_task_traits.h"
#include "ui/base/base_window.h"
#include "chrome/browser/ui/browser_tabstrip.h"
#include "chrome/browser/ui/tabs/tab_model.h"
#include "third_party/blink/public/common/input/web_mouse_event.h"
#include "third_party/blink/public/common/web_preferences/web_preferences.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_manager.h"
#include "chrome/browser/ui/exclusive_access/fullscreen_controller.h"
#include "chrome/browser/ui/find_bar/find_bar.h"
#include "chrome/browser/ui/find_bar/find_bar_controller.h"
#include "components/find_in_page/find_tab_helper.h"
#include "components/find_in_page/find_types.h"
#include "components/modal_browser/spring_animation.h"
#include "ui/gfx/range/range.h"
#include "chrome/browser/ui/browser_window/public/browser_collection_observer.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/browser_window/public/global_browser_collection.h"
#include "chrome/browser/ui/modal_browser/merlin_downloads.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_services.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_vocabulary.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_extension_popup.h"
#include "chrome/browser/ui/modal_browser/merlin_auto_pip.h"
#include "chrome/browser/merlin_adblock/own_rules.h"
#include "chrome/browser/merlin_adblock/site_look.h"
#include "chrome/browser/ui/modal_browser/merlin_extension_pins.h"
#include "chrome/browser/ui/modal_browser/merlin_peek.h"
#include "chrome/browser/ui/modal_browser/merlin_tab_groups.h"
#include "chrome/browser/ui/modal_browser/merlin_suggestions.h"
#include "chrome/browser/ui/modal_browser/merlin_tab_switcher.h"
#include "chrome/browser/ui/modal_browser/merlin_link_rules.h"
#include "chrome/browser/ui/modal_browser/merlin_page_color.h"
#include "chrome/browser/bookmarks/bookmark_model_factory.h"
#include "chrome/browser/ui/tabs/tab_enums.h"
#include "chrome/browser/ui/tabs/tab_muted_utils.h"
#include "components/bookmarks/browser/base_bookmark_model_observer.h"
#include "components/bookmarks/browser/bookmark_model.h"
#include "base/base64.h"
#include "base/hash/hash.h"
#include "content/public/browser/favicon_status.h"
#include "content/public/browser/navigation_entry.h"
#include "content/public/browser/page_navigator.h"
#include "base/strings/stringprintf.h"
#include "third_party/skia/include/core/SkColor.h"
#include "ui/gfx/codec/png_codec.h"
#include "ui/gfx/color_analysis.h"
#include "ui/gfx/color_utils.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/gfx/image/image_skia_rep.h"
#include "chrome/browser/themes/theme_service.h"
#include "chrome/browser/themes/theme_service_factory.h"
#include "components/split_tabs/split_tab_id.h"
#include "components/split_tabs/split_tab_visual_data.h"
#include "components/tabs/public/split_tab_data.h"
#include "chrome/browser/ui/modal_browser/modal_browser_controller.h"
#include "chrome/browser/ui/tabs/split_tab_metrics.h"
#include "ui/display/screen.h"
#include "ui/gfx/geometry/rect.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "chrome/browser/ui/tabs/tab_strip_model_observer.h"
#include "components/download/public/common/download_item.h"
#include "components/download/public/common/download_url_parameters.h"
#include "content/public/browser/download_manager.h"
#include "net/traffic_annotation/network_traffic_annotation.h"
#include "components/tabs/public/tab_interface.h"
#include "components/url_formatter/url_fixer.h"
#include "content/public/browser/browser_thread.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/visibility.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/spare_render_process_host_manager.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/render_widget_host_view.h"
#include "third_party/blink/public/common/input/web_input_event.h"
#include "ui/native_theme/native_theme.h"
#include "ui/native_theme/native_theme_observer.h"
#include "base/timer/timer.h"
#include "content/public/browser/media_session.h"
#include "components/zoom/zoom_controller.h"
#include "content/public/browser/host_zoom_map.h"
#include "mojo/public/cpp/bindings/receiver.h"
#include "net/base/registry_controlled_domains/registry_controlled_domain.h"
#include "services/media_session/public/cpp/media_metadata.h"
#include "services/media_session/public/mojom/media_session.mojom.h"

namespace {
BASE_FEATURE(kMerlinWarmAddressSpare, base::FEATURE_DISABLED_BY_DEFAULT);
BASE_FEATURE(kMerlinWarmLaunchSpare, base::FEATURE_DISABLED_BY_DEFAULT);
BASE_FEATURE(kMerlinEarlyAddressIntent, base::FEATURE_DISABLED_BY_DEFAULT);
BASE_FEATURE(kMerlinPrepareFirstWebPreferences, base::FEATURE_DISABLED_BY_DEFAULT);
BASE_FEATURE(kMerlinNativeStartIdle, base::FEATURE_DISABLED_BY_DEFAULT);

bool IsUncommittedStart(content::WebContents* contents) {
  if (!contents || contents->IsBeingDestroyed() || contents->IsLoading() ||
      contents->GetPrimaryMainFrame()->IsRenderFrameLive()) {
    return false;
  }
  auto* entry = contents->GetController().GetLastCommittedEntry();
  return entry && entry->IsInitialEntry() &&
         entry->GetVirtualURL() == GURL("about:blank");
}

void MaybeWarmStart(content::WebContents* contents, base::TimeDelta lifetime) {
  auto& manager = content::SpareRenderProcessHostManager::Get();
  if (!IsUncommittedStart(contents) || !manager.GetSpares().empty()) return;
  auto start = contents->GetWeakPtr();
  content::SpareRenderProcessHostManager::MaybeWarmupTemporarySpare(
      contents->GetBrowserContext(), lifetime);
  if (base::FeatureList::IsEnabled(kMerlinPrepareFirstWebPreferences) &&
      !manager.GetSpares().empty()) {
    // The first view consults the hardware and profile synchronously. Use
    // this page's cache and invalidations once, never on every keystroke.
    // Startup can block best-effort work until after the first page loads.
    content::GetUIThreadTaskRunner({base::TaskPriority::USER_VISIBLE})
        ->PostTask(FROM_HERE, base::BindOnce(
            [](base::WeakPtr<content::WebContents> page) {
              if (IsUncommittedStart(page.get())) {
                TRACE_EVENT("browser", "Merlin.PrepareFirstWebPreferences");
                page->GetOrCreateWebPreferences();
              }
            },
            std::move(start)));
  }
}

using Dict = base::DictValue;
using List = base::ListValue;
namespace shell = modal_browser::shell;
std::string WindowId(BrowserWindowInterface* b) {
  return base::NumberToString(b->GetSessionID().id());
}
std::string TabId(tabs::TabInterface* tab) {
  return base::NumberToString(tab->GetHandle().raw_value());
}
char* Encode(Dict value) {
  auto json = base::WriteJson(value).value_or("{\"ok\":false,\"error\":\"Encoding failed\"}");
  return strdup(json.c_str());
}
char* Error(std::string error) { return Encode(Dict().Set("ok", false).Set("error", std::move(error))); }
char* Ok(base::Value value = base::Value()) { return Encode(Dict().Set("ok", true).Set("value", std::move(value))); }
bool Enabled() {
  return base::CommandLine::ForCurrentProcess()->HasSwitch("merlin-shell");
}
// Shell windows: browser windows and the pop-ups pages open.
bool ShellWindowType(BrowserWindowInterface* b) {
  return b->GetType() == BrowserWindowInterface::TYPE_NORMAL ||
         b->GetType() == BrowserWindowInterface::TYPE_POPUP;
}
// Tab IDs are numeric; this one names the window's open extension popup.
constexpr std::string_view kExtensionPopupView = "extension-popup";
// And this one the window's peek (merlin_peek.h).
constexpr std::string_view kPeekView = "peek";
// Register the empty GPUI holder before it displays its first document.
constexpr std::string_view kPageHolder = "page-holder";
// Changes whenever the page's icon does. Hashed: a data: icon URL can be long.
std::string FaviconKey(content::WebContents* contents) {
  auto* entry = contents->GetController().GetLastCommittedEntry();
  if (!entry || !entry->GetFavicon().valid || entry->GetFavicon().image.IsEmpty()) return {};
  const auto& url = entry->GetFavicon().url;
  return base::NumberToString(base::PersistentHash(
      url.is_valid() ? url.spec() : entry->GetURL().DeprecatedGetOriginAsURL().spec()));
}
// "#RRGGBB" for an opaque colour.
std::string HexColor(SkColor color) {
  return base::StringPrintf("#%02X%02X%02X", SkColorGetR(color), SkColorGetG(color), SkColorGetB(color));
}
// Near-white colours say nothing about a site and would vanish on the shell.
bool Washed(SkColor color) {
  return color_utils::GetRelativeLuminance(color) > 0.86f;
}
// The colour the joined tab and toolbar take: the page's theme-color, else
// the main colour of its icon. Icons are analysed once per icon key.
std::string SiteColor(content::WebContents* contents, const std::string& key,
                      std::map<std::string, std::string>& icon_colors) {
  if (const auto theme = contents->GetThemeColor(); theme && SkColorGetA(*theme) == SK_AlphaOPAQUE && !Washed(*theme)) {
    return HexColor(*theme);
  }
  if (key.empty()) return {};
  if (const auto found = icon_colors.find(key); found != icon_colors.end()) return found->second;
  const gfx::ImageSkia image = contents->GetController().GetLastCommittedEntry()->GetFavicon().image.AsImageSkia();
  const gfx::ImageSkiaRep& rep = image.GetRepresentation(1.0f);
  std::string color;
  if (!rep.is_null() && !rep.GetBitmap().drawsNothing()) {
    const SkColor mean = color_utils::CalculateKMeanColorOfBitmap(rep.GetBitmap());
    if (!Washed(mean)) color = HexColor(SkColorSetA(mean, SK_AlphaOPAQUE));
  }
  icon_colors[key] = color;
  return color;
}
// The icon as a 2x PNG data URL, so it stays sharp on Retina displays.
base::Value FaviconData(content::WebContents* contents) {
  const auto key = FaviconKey(contents);
  if (key.empty()) return base::Value();
  const gfx::ImageSkia image = contents->GetController().GetLastCommittedEntry()->GetFavicon().image.AsImageSkia();
  const gfx::ImageSkiaRep& rep = image.GetRepresentation(2.0f);
  if (rep.is_null()) return base::Value();
  const auto png = gfx::PNGCodec::EncodeBGRASkBitmap(rep.GetBitmap(), /*discard_transparency=*/false);
  if (!png) return base::Value();
  return base::Value(Dict().Set("key", key).Set("url", "data:image/png;base64," + base::Base64Encode(*png)));
}
// Query IDs come from the shell; they only match results to their query.
bool ValidToken(const std::string* token) {
  return token && !token->empty() && token->size() <= 64 &&
         std::all_of(token->begin(), token->end(), [](char c) {
           return base::IsAsciiAlphaNumeric(c) || c == '-' || c == '_';
         });
}
// Listens to one tab's media session, so a track change, a pause or a play
// in a tab in the background refreshes the snapshot (its `media`). Sound
// starting and stopping reaches the window as a tab change already, but a
// paused session is silent and its metadata changes say nothing.
class MediaWatch : public media_session::mojom::MediaSessionObserver {
 public:
  MediaWatch(content::MediaSession* session, base::RepeatingClosure changed)
      : changed_(std::move(changed)) {
    session->AddObserver(receiver_.BindNewPipeAndPassRemote());
    receiver_.set_disconnect_handler(base::BindOnce(&MediaWatch::Gone, base::Unretained(this)));
  }
  // The session went with its page or its tab: a new one needs a new watch.
  bool connected() const { return receiver_.is_bound(); }
  void MediaSessionInfoChanged(media_session::mojom::MediaSessionInfoPtr) override { changed_.Run(); }
  void MediaSessionMetadataChanged(const std::optional<media_session::MediaMetadata>&) override { changed_.Run(); }
  void MediaSessionActionsChanged(const std::vector<media_session::mojom::MediaSessionAction>&) override { changed_.Run(); }
  void MediaSessionImagesChanged(
      const base::flat_map<media_session::mojom::MediaSessionImageType, std::vector<media_session::MediaImage>>&) override {}
  void MediaSessionPositionChanged(const std::optional<media_session::MediaPosition>& told) override {
    if (Follow(told, playing_)) changed_.Run();
  }
  // Takes in where the track is, and says whether that is news. The shell
  // counts on from there by itself, so only a jump, a stop, going on and
  // another length are: pages repeat their position several times a second.
  bool Follow(const std::optional<media_session::MediaPosition>& told, bool playing) {
    playing_ = playing;
    // A live stream has no end, and some players don't say.
    if (!told || !told->duration().is_positive() || told->duration().is_max())
      return std::exchange(place_, std::nullopt).has_value();
    const auto now = base::TimeTicks::Now();
    const double length = told->duration().InSecondsF();
    // A page that tells its position itself can forget to say that it
    // paused: then the track stays where it had come to.
    const double rate = playing ? told->playback_rate() : 0;
    double at = place_ ? std::clamp(place_->at + place_->rate * (now - place_->from).InSecondsF(), 0.0, length) : 0;
    bool jumped = !place_;
    if (!place_ || told->last_updated_time() != told_at_) {
      told_at_ = told->last_updated_time();
      const double there = told->GetPositionAtTime(playing ? now : told_at_).InSecondsF();
      jumped = jumped || std::abs(there - at) > kJump;
      if (jumped || rate != place_->rate) at = there;
    }
    if (!jumped && rate == place_->rate && length == place_->length) return false;
    // The clock is read once: the same moment has to be the same number in
    // every snapshot, or each would look like a change.
    place_ = Place{at, rate, length, now, base::Time::Now().InMillisecondsFSinceUnixEpoch()};
    return true;
  }
  base::Value place(bool winds) const {
    if (!place_) return base::Value();
    return base::Value(Dict().Set("at", place_->at).Set("since", place_->since).Set("length", place_->length)
                           .Set("rate", place_->rate).Set("winds", winds));
  }
 private:
  // Seconds. Less than this is the two clocks running apart.
  static constexpr double kJump = 0.5;
  struct Place { double at; double rate; double length; base::TimeTicks from; double since; };
  void Gone() { receiver_.reset(); }
  base::RepeatingClosure changed_;
  bool playing_ = false;
  std::optional<Place> place_;
  base::TimeTicks told_at_;
  mojo::Receiver<media_session::mojom::MediaSessionObserver> receiver_{this};
};

struct Listener { MerlinEventCallback callback; raw_ptr<void> context; };
class Registry;
Registry& GetRegistry();

struct ShellPrompt {
  Dict description;
  base::OnceCallback<void(modal_browser::ShellPromptReply)> reply;
  modal_browser::ShellPromptReply draft;
  base::TimeTicks shown;
};
bool ShellFlag(NSString* key) {
  return [[NSUserDefaults.standardUserDefaults stringForKey:key] isEqualToString:@"on"];
}


class WindowState : public TabStripModelObserver, public content::WebContentsObserver,
                    public download::AllDownloadItemNotifier::Observer, public ui::NativeThemeObserver,
                    public bookmarks::BaseBookmarkModelObserver, public MediaStreamCaptureIndicator::Observer {
 public:
  explicit WindowState(BrowserWindowInterface* browser) : auto_pip(browser), browser_(browser) {
    browser_->GetTabStripModel()->AddObserver(this);
    Observe(browser_->GetTabStripModel()->GetActiveWebContents());
    prefs_.Init(browser_->GetProfile()->GetPrefs());
    prefs_.Add(modal_browser::kAutoPipPref,
        base::BindRepeating(&modal_browser::MerlinAutoPip::PreferenceChanged,
                            base::Unretained(&auto_pip)));
    prefs_.Add(merlin_adblock::kHiddenPref,
               base::BindRepeating(&WindowState::Changed, base::Unretained(this)));
    // The toolbar follows a page whose colours changed, once it has drawn.
    prefs_.Add(merlin_adblock::kLooksPref, base::BindRepeating([](WindowState* window) {
      window->Changed();
      window->SampleEdgeSoon();
    }, base::Unretained(this)));
    pins_ = std::make_unique<modal_browser::ExtensionPins>(browser_->GetProfile(),
        base::BindRepeating(&WindowState::ScheduleSnapshot, base::Unretained(this)));
    prefs_.Add("merlin.shell.appearance", base::BindRepeating([](WindowState* window) {
      window->Changed();
      window->SampleEdgeSoon();
    }, base::Unretained(this)));
    switcher = std::make_unique<modal_browser::TabSwitcher>(
        browser_, base::BindRepeating(&WindowState::Changed, base::Unretained(this)));
    content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
        &WindowState::WatchDownloads, weak_factory_.GetWeakPtr()));
    // The page's edge colour is read only after an event. A quiet page
    // costs no periodic wakeups (7.7). A sticky header that
    // changes colour as the page scrolls is read once the scroll ends.
    scrolls_.Watch(web_contents());
    theme_.Observe(ui::NativeTheme::GetInstanceForNativeUi());
    matches_page_ = MatchesPage();
    base::WeakPtr<WindowState> weak = weak_factory_.GetWeakPtr();
    defaults_observer_ = [NSNotificationCenter.defaultCenter
        addObserverForName:NSUserDefaultsDidChangeNotification object:NSUserDefaults.standardUserDefaults
                     queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification*) {
      if (!weak) return;
      const bool match = MatchesPage();
      if (std::exchange(weak->matches_page_, match) == match) return;
      if (match) {
        weak->SampleEdgeSoon();
      } else {
        weak->edge_after_scroll_.Stop();
        weak->edge_soon_.Stop();
      }
    }];
    // A page's zoom, however it changed (the menu, a pinch, Command-plus, a
    // site's own zoom carried to another tab), for the shell's zoom HUD.
    zoom_changes_ = content::HostZoomMap::GetDefaultForBrowserContext(browser_->GetProfile())
        ->AddZoomLevelChangedCallback(base::BindRepeating(
            [](base::WeakPtr<WindowState> window, const content::HostZoomMap::ZoomLevelChange&) {
              if (window) window->Changed();
            }, weak_factory_.GetWeakPtr()));
    // Each tab says whether its page is bookmarked (the address field's star).
    if (auto* model = BookmarkModelFactory::GetForBrowserContext(browser_->GetProfile())) bookmarks_.Observe(model);
    // And whether it uses the camera or the microphone (the toolbar's corner).
    capture_.Observe(CaptureIndicator());
    if (browser_->GetType() == BrowserWindowInterface::TYPE_NORMAL && !browser_->GetProfile()->IsOffTheRecord())
      tidy_timer_.Start(FROM_HERE, base::Minutes(10), this, &WindowState::TidyOldTabs);
  }
  ~WindowState() override {
    [NSNotificationCenter.defaultCenter removeObserver:defaults_observer_];
    browser_->GetTabStripModel()->RemoveObserver(this);
    // Resolve abandoned requests asynchronously, outside collection teardown.
    for (auto& prompt : prompts) {
      if (prompt.reply) content::GetUIThreadTaskRunner({})->PostTask(
          FROM_HERE, base::BindOnce(std::move(prompt.reply), modal_browser::ShellPromptReply()));
    }
  }
  std::deque<ShellPrompt> prompts;
  bool onboarding = false;
  base::WeakPtr<content::WebContents> launch_start;
  void MaybeWarmLaunch() {
    if (!launch_start || !shell_ready) return;
    // The first snapshot has been drawn. Yield to input, then make sure
    // it's still the only tab and the user hasn't already navigated. Avoid
    // the best-effort queue which waits for a web page on a native Start.
    content::GetUIThreadTaskRunner({base::TaskPriority::USER_VISIBLE})
        ->PostTask(FROM_HERE, base::BindOnce(
            [](base::WeakPtr<WindowState> state,
               base::WeakPtr<content::WebContents> page) {
              if (!state || !page || state->onboarding) return;
              auto* strip = state->browser()->GetTabStripModel();
              if (strip->count() == 1 && strip->GetActiveWebContents() == page.get()) {
                TRACE_EVENT("browser", "Merlin.WarmLaunchSpare");
                MaybeWarmStart(page.get(), base::Seconds(4));
              }
            },
            weak_factory_.GetWeakPtr(), std::move(launch_start)));
  }
  // What this window's interface last said about itself (shell.report): how
  // many times a root has shown its first snapshot, how many times its error
  // boundary caught a failure, and the last one. For the log and the tests.
  int shell_ready = 0;
  int shell_failures = 0;
  std::string shell_last_error;
  // Ctrl-Tab's cards.
  std::unique_ptr<modal_browser::TabSwitcher> switcher;
  // Address-bar suggestions, created on first use.
  std::unique_ptr<modal_browser::MerlinSuggestions> suggestions;
  std::string suggest_query;
  // The extensions kept in the toolbar.
  std::unique_ptr<modal_browser::ExtensionPins> pins_;
  void Suggest(const std::string& query, const std::string& text, bool prevent_inline);
  // Opens a suggestion; false when the results changed since `query`.
  // Opens result `index` of `query`, the latest query. With `url`, only if
  // that result is still `url`: Chromium's list updates as results arrive,
  // so an index alone could name another match than the row the shell showed.
  // `again` opens a page that is open in a tab once more, beside it.
  bool OpenSuggestion(const std::string& query, size_t index, const std::string* url, bool new_tab,
                      bool again = false);
  // What the page has taken over, and how often that was to be said
  // (SetShellAccess); `access_said` is the last of those times the shell has
  // put on screen.
  base::Value access;
  int access_times = 0;
  int access_said = 0;
  Dict find = Dict().Set("visible", false).Set("text", "").Set("matches", 0).Set("ordinal", 0).Set("focus", 0);
  std::string find_focused_tab;
  void OnTabStripModelChanged(TabStripModel*, const TabStripModelChange&,
                              const TabStripSelectionChange&) override;
  void OnTabChangedAt(tabs::TabInterface* tab, TabChangeType) override { TabChanged(tab); }
  // Pinning a tab that keeps its place (the first, or the only one) moves
  // nothing, so OnTabStripModelChanged never hears of it.
  void OnTabPinnedStateChanged(tabs::TabInterface*, int) override { Changed(); }
  void OnTabGroupChanged(const TabGroupChange&) override { Changed(); }
  void TabGroupedStateChanged(TabStripModel*, std::optional<tab_groups::TabGroupId>,
                              std::optional<tab_groups::TabGroupId>, tabs::TabInterface*, int) override { Changed(); }
  void DidStartLoading() override { ActiveChanged(); }
  void DidStopLoading() override { ActiveChanged(); SampleEdgeSoon(); }
  void OnVisibilityChanged(content::Visibility visibility) override {
    if (visibility == content::Visibility::VISIBLE) SampleEdgeSoon();
  }
  void RenderFrameHostChanged(content::RenderFrameHost*, content::RenderFrameHost* now) override {
    if (now && now->IsInPrimaryMainFrame()) scrolls_.Watch(web_contents());
  }
  void RenderViewReady() override { scrolls_.Watch(web_contents()); }
  // Modal scrolling (j, k, gg, G) runs in the page; its scroll ends later.
  void PageScrolled() { if (matches_page_) edge_after_scroll_.Start(FROM_HERE, base::Milliseconds(600),
      base::BindOnce(&WindowState::SampleEdge, base::Unretained(this), false)); }
  // The system appearance changed: pages that follow it restyle.
  void OnNativeThemeUpdated(ui::NativeTheme*) override { SampleEdgeSoon(); }
  void DocumentOnLoadCompletedInPrimaryMainFrame() override { SampleEdgeSoon(); }
  void PrimaryPageChanged(content::Page&) override { ActiveChanged(); }
  void DidStartNavigation(content::NavigationHandle* navigation) override;
  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void DidFirstVisuallyNonEmptyPaint() override;
  bool ShowsStartPage(content::WebContents* contents) const;
  // The joined tab and toolbar take the site's colour.
  void DidChangeThemeColor() override { ActiveChanged(); SampleEdgeSoon(); }
  // Mixed content, a certificate warning proceeded past: the lock follows.
  void DidChangeVisibleSecurityState() override { ActiveChanged(); }
  // The shell shows a crashed page's own view (no sad tab: BrowserView draws it).
  void PrimaryMainFrameRenderProcessGone(base::TerminationStatus) override { ActiveChanged(); }
  // Bookmarks added, removed or moved anywhere (the Library, another window, sync).
  void BookmarkModelChanged() override { ++bookmark_revision_; Changed(); }
  void BookmarkModelBeingDeleted() override { bookmarks_.Reset(); }
  // A page took up the camera or the microphone, or let go of it.
  void OnIsCapturingVideoChanged(content::WebContents* contents, bool) override { CaptureChanged(contents); }
  void OnIsCapturingAudioChanged(content::WebContents* contents, bool) override { CaptureChanged(contents); }
  void CaptureChanged(content::WebContents* contents) {
    auto* tab = tabs::TabInterface::MaybeGetFromContents(contents);
    if (tab && tab->GetBrowserWindowInterface() == browser_) TabChanged(tab);
  }
  static MediaStreamCaptureIndicator* CaptureIndicator() {
    return MediaCaptureDevicesDispatcher::GetInstance()->GetMediaStreamCaptureIndicator().get();
  }
  void DownloadsChanged(download::DownloadItem* updated = nullptr) {
    // Progress, pause and completion do not affect start order. A resumed
    // download outside the list can join it, so reselect in that case.
    if (!updated || !std::ranges::contains(recent_download_ids_, updated->GetId()))
      recent_download_ids_.clear();
    recent_downloads_.reset();
    ScheduleSnapshot();
  }
  void OnManagerInitialized(content::DownloadManager*) override { DownloadsChanged(); }
  void OnManagerGoingDown(content::DownloadManager*) override {
    recent_download_ids_.clear();
    recent_downloads_.emplace();
  }
  void OnDownloadCreated(content::DownloadManager*, download::DownloadItem*) override { DownloadsChanged(); }
  void OnDownloadUpdated(content::DownloadManager*, download::DownloadItem* item) override { DownloadsChanged(item); }
  void OnDownloadRemoved(content::DownloadManager*, download::DownloadItem*) override { DownloadsChanged(); }
  void OnDownloadDestroyed(content::DownloadManager*, download::DownloadItem*) override { DownloadsChanged(); }
  void WatchDownloads() {
    downloads_ = std::make_unique<download::AllDownloadItemNotifier>(browser_->GetProfile()->GetDownloadManager(), this);
    DownloadsChanged();
  }
  void Changed();
  void TabChanged(tabs::TabInterface* tab);
  void ActiveChanged() { TabChanged(browser_->GetTabStripModel()->GetActiveTab()); }
  bool tab_updates = false;
  bool tab_splices = false;
  bool tab_ranges = false;
  // Only defer updates from other windows. This window's own navigation
  // events still drive WebKit routing, crash handling and session state.
  bool peer_refresh_pending = false;
  void PeerChanged() {
    auto* window = browser_->GetWindow();
    if (window && (!window->IsVisible() || window->IsMinimized())) {
      peer_refresh_pending = true;
      return;
    }
    ScheduleSnapshot();
  }
  void ScheduleSnapshot();
  int revision() const { return revision_; }
  bool SharesTabs();
  bool IsSharedTab(int index);
  static bool CanShare(tabs::TabInterface* tab);
  Dict DescribeTab(tabs::TabInterface* tab);
  void TidyOldTabs();
  // Asks the page behind which `tab` has just opened for the words of the
  // link that did it: they travel to the tab (DescribeTab's `linkText`).
  void ReadLinkWords(tabs::TabInterface* tab);
  bool toolbar_hidden = false;
  int last_link_modifiers = 0;
  base::TimeTicks last_link_click;
  void DidChangeVerticalScrollDirection(viz::VerticalScrollDirection direction) override {
    if (!ShellFlag(@"MerlinShell.hideToolbarOnScroll") || direction == viz::VerticalScrollDirection::kNull)
      return;
    const bool hidden = direction == viz::VerticalScrollDirection::kDown;
    if (hidden != toolbar_hidden) {
      toolbar_hidden = hidden;
      Changed();
    }
  }
  void SyncSplitVisibility();
  void OnSplitTabChanged(const SplitTabChange& change) override {
    Changed();
    auto_pip.TabsChanged();
    auto* active = change.model->GetActiveTab();
    if (!active) return;
    // A responsive header can change colour at the new width without a
    // change of active tab. After :only the split is already gone, so use
    // its former members. Coalesce resize events until layout has settled.
    if (change.type == SplitTabChange::Type::kRemoved) {
      if (!std::ranges::any_of(change.GetRemovedChange()->tabs(),
                               [active](const auto& member) { return member.first == active; }))
        return;
    } else if (active->GetSplit() != change.split_id) {
      return;
    }
    SampleEdgeAfterLayout();
  }
  modal_browser::MerlinAutoPip auto_pip;
  void Deliver();
  void OnSuggestions(const std::vector<modal_browser::MerlinSuggestions::Suggestion>& results);
  Dict Snapshot(const std::vector<int>* changed = nullptr);
  BrowserWindowInterface* browser() { return browser_; }
  // The view that holds the active page when it is shown alone (no split);
  // a tab switch moves the new page into it without waiting for React.
  NSView* __weak page_container = nil;
 private:
  raw_ptr<BrowserWindowInterface> browser_;
  int revision_ = 0;
  int bookmark_revision_ = 0;
  int delivered_revision_ = -1;
  bool all_tabs_dirty_ = true;
  std::set<tabs::TabHandle> dirty_tabs_;
  modal_browser::PendingTabSplice pending_splice_;
  bool delivery_pending_ = false;
  bool propagate_shared_ = false;
  base::TimeTicks last_delivery_;
  void StopHoldingStartPage();
  // Match the active page's top edge after it has styled itself.
  static bool MatchesPage() {
    NSString* style = [NSUserDefaults.standardUserDefaults stringForKey:@"MerlinShell.toolbarColor"];
    // Absent or unrecognised values default to Match in the shell.
    return ![style isEqualToString:@"soft"] && ![style isEqualToString:@"vivid"] &&
           ![style isEqualToString:@"workspace"] && ![style isEqualToString:@"white"];
  }
  id __strong defaults_observer_ = nil;
  bool matches_page_ = true;
  void SampleEdge(bool retry_if_unavailable);
  void SampleEdgeSoon();
  void SampleEdgeAfterLayout();
  base::RepeatingTimer tidy_timer_;
  base::OneShotTimer edge_soon_;
  base::OneShotTimer edge_after_scroll_;
  // The end of a wheel, trackpad or fling scroll on the active page.
  class ScrollWatcher : public content::RenderWidgetHost::InputEventObserver,
                        public content::RenderWidgetHostObserver {
   public:
    explicit ScrollWatcher(WindowState* window) : window_(window) {}
    ~ScrollWatcher() override { Watch(nullptr); }
    void Watch(content::WebContents* contents) {
      auto* view = contents ? contents->GetRenderWidgetHostView() : nullptr;
      content::RenderWidgetHost* host = view ? view->GetRenderWidgetHost() : nullptr;
      if (host == host_) return;
      if (host_) { host_->RemoveInputEventObserver(this); host_->RemoveObserver(this); }
      host_ = host;
      if (host_) { host_->AddInputEventObserver(this); host_->AddObserver(this); }
    }
    void OnInputEvent(const content::RenderWidgetHost&, const blink::WebInputEvent& event,
                      InputEventSource) override {
      if (event.GetType() == blink::WebInputEvent::Type::kGestureScrollEnd) window_->PageScrolled();
      if (event.GetType() == blink::WebInputEvent::Type::kMouseUp &&
          static_cast<const blink::WebMouseEvent&>(event).button == blink::WebMouseEvent::Button::kLeft) {
        window_->last_link_modifiers = event.GetModifiers();
        window_->last_link_click = base::TimeTicks::Now();
      }
    }
    void RenderWidgetHostDestroyed(content::RenderWidgetHost* host) override {
      if (host == host_) Watch(nullptr);
    }
   private:
    raw_ptr<WindowState> window_;
    raw_ptr<content::RenderWidgetHost> host_ = nullptr;
  };
  ScrollWatcher scrolls_{this};
  base::ScopedObservation<ui::NativeTheme, ui::NativeThemeObserver> theme_{this};
  base::ScopedObservation<bookmarks::BookmarkModel, bookmarks::BookmarkModelObserver> bookmarks_{this};
  base::ScopedObservation<MediaStreamCaptureIndicator, MediaStreamCaptureIndicator::Observer> capture_{this};
  // The words of the links behind the last few tabs opened from a page.
  std::deque<std::pair<tabs::TabHandle, std::string>> link_words_;
  // A navigation that started on the start page, and then the page it
  // committed to, which is drawing its first content: the shell keeps the
  // start page up meanwhile instead of an empty page.
  int64_t navigation_from_start_ = 0;
  base::WeakPtr<content::WebContents> painting_;
  base::OneShotTimer paint_timeout_;
  // Icon colours by icon key (see SiteColor).
  std::map<std::string, std::string> icon_colors_;
  // The tab's media, for the sidebar's player and its icon's badge: absent
  // when it has none that can be played or paused.
  base::Value Media(content::WebContents* contents);
  base::CallbackListSubscription zoom_changes_;
  // Keyed by the tab's contents only to find a watch again; never followed.
  std::map<const content::WebContents*, std::unique_ptr<MediaWatch>> media_;
  PrefChangeRegistrar prefs_;
  std::optional<List> recent_downloads_;
  std::vector<uint32_t> recent_download_ids_;
  std::unique_ptr<download::AllDownloadItemNotifier> downloads_;
  base::WeakPtrFactory<WindowState> weak_factory_{this};
};

class Registry : public BrowserCollectionObserver {
 public:
  Registry() : session(base::Uuid::GenerateRandomV4().AsLowercaseString()) {
    observation.Observe(GlobalBrowserCollection::GetInstance());
    GlobalBrowserCollection::GetInstance()->ForEach([this](BrowserWindowInterface* b) {
      OnBrowserCreated(b); return true;
    });
  }
  void OnBrowserCreated(BrowserWindowInterface* b) override {
    if (!ShellWindowType(b) || windows.contains(WindowId(b))) return;
    TRACE_EVENT("browser", "Merlin.Shell.AttachWindow");
    auto state = std::make_unique<WindowState>(b);
    auto* profile = b->GetProfile();
    // An upgrade must never infer a first launch from a missing preference.
    // Only the owning window can finish setup or submit an import.
    if (b->GetType() == BrowserWindowInterface::TYPE_NORMAL &&
        !profile->IsOffTheRecord() && profile->IsRegularProfile() &&
        !base::CommandLine::ForCurrentProcess()->HasSwitch(switches::kNoFirstRun) &&
        !std::ranges::any_of(windows, [](const auto& entry) { return entry.second->onboarding; })) {
      auto* prefs = profile->GetPrefs();
      const auto& status = prefs->GetString("merlin.voyager");
      // Profile::IsNewProfile() also returns true for an existing profile
      // when the first-run sentinel is missing. Check the actual prefs store.
      const bool new_store = prefs->GetInitializationStatus() ==
                             PrefService::INITIALIZATION_STATUS_CREATED_NEW_PREF_STORE;
      if (status == "pending" ||
          (status.empty() && first_run::IsChromeFirstRun() && new_store)) {
        state->onboarding = true;
        prefs->SetString("merlin.voyager", "pending");
      }
    }
    windows.emplace(WindowId(b), std::move(state));
  }
  void OnBrowserClosed(BrowserWindowInterface* b) override {
    windows.erase(WindowId(b));
    bool profile_has_window = false;
    for (const auto& [_, state] : windows) {
      if (state->browser()->GetProfile() != b->GetProfile()) continue;
      profile_has_window = true;
      if (state->SharesTabs()) state->ScheduleSnapshot();
    }
    if (!profile_has_window) shared_orders.erase(b->GetProfile());
  }
  void Emit(Dict event) {
    if (!reply_waiters.empty()) TakeReplyWaiter(event);
    TRACE_EVENT("browser", "Merlin.Shell.EncodeAndDeliver");
    const auto json = base::WriteJson(event);
    if (!json) return;
    TRACE_EVENT("browser", "Merlin.Shell.Notify", "bytes", json->size());
    // Callbacks can unsubscribe while delivering an event.
    const auto copy = listeners;
    for (const auto& [id, listener] : copy)
      if (listeners.contains(id)) listener.callback(json->c_str(), listener.context);
  }
  // browserctl shell-call (tests/e2e only): a request waiting for its
  // "reply" event, by window and request ID.
  using ReplyKey = std::pair<std::string, std::string>;
  std::map<ReplyKey, base::OnceCallback<void(const Dict&)>> reply_waiters;
  void TakeReplyWaiter(const Dict& event) {
    const auto* type = event.FindString("type");
    const auto* window = event.FindString("windowId");
    const auto* request = event.FindString("requestId");
    if (!type || *type != "reply" || !window || !request) return;
    FinishReplyWaiter({*window, *request}, event);
  }
  void FinishReplyWaiter(const ReplyKey& key, const Dict& reply) {
    const auto it = reply_waiters.find(key);
    if (it == reply_waiters.end()) return;
    auto waiter = std::move(it->second);
    reply_waiters.erase(it);
    std::move(waiter).Run(reply);
  }
  std::map<std::string, std::unique_ptr<WindowState>> windows;
  std::map<Profile*, std::vector<std::string>> shared_orders;
  std::map<uint64_t, Listener> listeners;
  uint64_t next_listener = 0;
  const std::string session;
  base::ScopedObservation<GlobalBrowserCollection, BrowserCollectionObserver> observation{this};
};
Registry& GetRegistry() { static base::NoDestructor<Registry> registry; return *registry; }
void WindowState::Changed() {
  all_tabs_dirty_ = true;
  propagate_shared_ = true;
  ScheduleSnapshot();
}
void WindowState::TabChanged(tabs::TabInterface* tab) {
  // Resolve these only after strip mutation. A burst touching many tabs is
  // cheaper as one full pass than repeated handle-to-index lookups.
  if (!all_tabs_dirty_ && tab) {
    dirty_tabs_.insert(tab->GetHandle());
    // New rows must be sent anyway. Limit unrelated updates separately.
    if (dirty_tabs_.size() > 16 + pending_splice_.insertions()) all_tabs_dirty_ = true;
  }
  propagate_shared_ = true;
  ScheduleSnapshot();
}
void WindowState::ScheduleSnapshot() {
  ++revision_;
  // Never call into JS while TabStripModel is in a mutation/notification.
  // Coalesce download progress and cancel pending delivery when the window closes.
  // At most one snapshot a frame: a page load, a busy download or a test
  // harness can change a window many times a frame, and each snapshot is
  // serialized, parsed and rendered by React.
  if (delivery_pending_) return;
  delivery_pending_ = true;
  constexpr base::TimeDelta kFrame = base::Milliseconds(16);
  const base::TimeDelta wait = kFrame - (base::TimeTicks::Now() - last_delivery_);
  content::GetUIThreadTaskRunner({})->PostDelayedTask(FROM_HERE,
      base::BindOnce(&WindowState::Deliver, weak_factory_.GetWeakPtr()),
      wait.is_positive() ? wait : base::TimeDelta());
}
void WindowState::Deliver() {
  delivery_pending_ = false;
  last_delivery_ = base::TimeTicks::Now();
  const bool propagate = std::exchange(propagate_shared_, false);
  // Only clients which explicitly requested updates can receive partial
  // tab lists. Shared tabs use a separate ordering across multiple strips.
  const bool shared = SharesTabs();
  bool incremental = tab_updates && !shared && !all_tabs_dirty_ && delivered_revision_ >= 0;
  auto* strip = browser_->GetTabStripModel();
  std::vector<int> changed;
  if (incremental) {
    changed.reserve(dirty_tabs_.size());
    for (const auto& handle : dirty_tabs_) {
      const int i = strip->GetIndexOfTab(handle.Get());
      if (!strip->ContainsIndex(i)) {
        incremental = false;
        break;
      }
      changed.push_back(i);
    }
  }
  dirty_tabs_.clear();
  auto splice = std::exchange(pending_splice_, {});
  all_tabs_dirty_ = false;
  auto snapshot = Snapshot(incremental ? &changed : nullptr);
  if (incremental) {
    List indices;
    indices.reserve(changed.size());
    for (int i : changed) indices.Append(i);
    auto update = Dict().Set("baseRevision", delivered_revision_)
        .Set("count", strip->count()).Set("indices", std::move(indices));
    if (!splice.empty()) update.Set("splice", std::move(splice).ToValue());
    snapshot.Set("tabUpdate", std::move(update));
  }
  delivered_revision_ = shared ? -1 : revision_;
  GetRegistry().Emit(Dict().Set("type", "snapshot").Set("snapshot", std::move(snapshot)));
  if (propagate && SharesTabs()) {
    for (const auto& [id, peer] : GetRegistry().windows) {
      if (peer.get() != this && peer->SharesTabs() && peer->browser()->GetProfile() == browser_->GetProfile())
        peer->PeerChanged();
    }
  }
}
bool CommittedStartPage(content::WebContents* contents) {
  auto* entry = contents->GetController().GetLastCommittedEntry();
  if (!entry) return false;
  // A native start tab still has its initial entry. Keep the start surface
  // over the first navigation until the destination has painted too.
  if (entry->IsInitialEntry()) return entry->GetVirtualURL() == GURL("about:blank");
  return modal_browser::IsShellStartUrl(entry->GetURL());
}
bool WindowState::ShowsStartPage(content::WebContents* contents) const {
  if (modal_browser::IsShellStartUrl(contents->GetVisibleURL())) return true;
  // Typed on the start page: until it commits, and then until it has drawn.
  if (contents == web_contents() && navigation_from_start_ && CommittedStartPage(contents)) return true;
  return painting_ && painting_.get() == contents;
}
void WindowState::DidStartNavigation(content::NavigationHandle* navigation) {
  if (!navigation->IsInPrimaryMainFrame() || navigation->IsSameDocument()) return;
  navigation_from_start_ = CommittedStartPage(web_contents()) ? navigation->GetNavigationId() : 0;
  if (!navigation_from_start_) return;
  // A fast local response can commit before the shell's next frame. The
  // new renderer takes its initial size from this NSView, even before it
  // enters the window. Size it now without changing focus or visibility.
  NSView* holder = page_container;
  auto* strip = browser_->GetTabStripModel();
  const int index = strip->active_index();
  if (holder.window && !NSIsEmptyRect(holder.bounds) && index >= 0 &&
      strip->GetActiveWebContents() == web_contents() && !strip->GetSplitForTab(index) &&
      browser_->GetWindow() && holder.window == browser_->GetWindow()->GetNativeWindow().GetNativeNSWindow()) {
    NSView* page = web_contents()->GetNativeView().GetNativeNSView();
    if (!page.superview) page.frame = holder.bounds;
  }
}
void WindowState::SampleEdge(bool retry_if_unavailable) {
  if (!matches_page_ || !web_contents() || CommittedStartPage(web_contents())) return;
  const bool started = modal_browser::PageEdgeColor::Sample(web_contents(),
      base::BindRepeating(&WindowState::ActiveChanged, weak_factory_.GetWeakPtr()));
  if (!started && retry_if_unavailable &&
      web_contents()->GetVisibility() == content::Visibility::VISIBLE) {
    SampleEdgeAfterLayout();
  }
}
void WindowState::SampleEdgeSoon() {
  if (!matches_page_ || !web_contents() || CommittedStartPage(web_contents()) ||
      edge_soon_.IsRunning()) return;
  // A copy request on the first frame forces extra compositing before
  // presentation. Read once after the paint and load events have settled.
  // Switching away cancels the read, including while cycling through tabs.
  edge_soon_.Start(FROM_HERE, base::Milliseconds(160),
      base::BindOnce(&WindowState::SampleEdge, base::Unretained(this), true));
}
void WindowState::SampleEdgeAfterLayout() {
  if (!matches_page_) return;
  edge_soon_.Start(FROM_HERE, base::Milliseconds(250),
      base::BindOnce(&WindowState::SampleEdge, base::Unretained(this), false));
}
void WindowState::DidFinishNavigation(content::NavigationHandle* navigation) {
  if (navigation->IsInPrimaryMainFrame() && !navigation->IsSameDocument() && navigation->HasCommitted()) {
    edge_soon_.Stop();
    edge_after_scroll_.Stop();
    modal_browser::PageEdgeColor::PageChanged(web_contents());
  }
  if (!navigation->IsInPrimaryMainFrame() || navigation->IsSameDocument() ||
      navigation->GetNavigationId() != navigation_from_start_)
    return;
  navigation_from_start_ = 0;
  if (navigation->HasCommitted() && !modal_browser::IsShellStartUrl(navigation->GetURL())) {
    painting_ = web_contents()->GetWeakPtr();
    // A page that never draws anything still replaces the start page.
    paint_timeout_.Start(FROM_HERE, base::Seconds(3),
        base::BindOnce(&WindowState::StopHoldingStartPage, base::Unretained(this)));
  }
  // Only the observed tab can be leaving Start. Keep both the commit and
  // first-paint snapshots incremental even with a long tab strip.
  ActiveChanged();
}
void WindowState::DidFirstVisuallyNonEmptyPaint() {
  SampleEdgeSoon();
  if (painting_ && painting_.get() == web_contents()) StopHoldingStartPage();
}
void WindowState::StopHoldingStartPage() {
  paint_timeout_.Stop();
  if (!painting_) return;
  const bool active = painting_.get() == web_contents();
  painting_.reset();
  if (active) {
    ActiveChanged();
  } else {
    // A selection change can end the hold on the previously active tab.
    Changed();
  }
}
void WindowState::TidyOldTabs() {
  NSString* value = [NSUserDefaults.standardUserDefaults stringForKey:@"MerlinShell.tabTidyHours"];
  const int hours = [value intValue];
  if (hours != 12 && hours != 24 && hours != 168) return;
  auto* strip = browser_->GetTabStripModel();
  const base::Time cutoff = base::Time::Now() - base::Hours(hours);
  for (int i = strip->count() - 1; i >= strip->IndexOfFirstNonPinnedTab(); --i) {
    auto* tab = strip->GetTabAtIndex(i);
    auto* contents = tab->GetContents();
    const auto active_time = tab->GetLastActiveTime();
    if (i == strip->active_index() || tab->IsVisible() || tab->GetSplit() ||
        active_time.is_null() || active_time >= cutoff || contents->IsCurrentlyAudible() ||
        contents->NeedToFireBeforeUnloadOrUnloadEvents() ||
        !contents->GetVisibleURL().SchemeIsHTTPOrHTTPS())
      continue;
    auto* session = content::MediaSession::GetIfExists(contents);
    if (session) {
      const auto info = session->GetMediaSessionInfoSync();
      if (info && info->playback_state == media_session::mojom::MediaPlaybackState::kPlaying)
        continue;
    }
    strip->CloseWebContentsAt(i, TabCloseTypes::CLOSE_CREATE_HISTORICAL_TAB);
  }
}

void WindowState::OnTabStripModelChanged(TabStripModel* model, const TabStripModelChange& change,
                                        const TabStripSelectionChange& selection) {
  if (selection.active_tab_changed()) toolbar_hidden = false;
  // Drop only the affected media subscriptions when a tab moves, closes,
  // or gets a replacement WebContents (including discards).
  if (change.type() == TabStripModelChange::kRemoved) {
    for (const auto& removed : change.GetRemove()->contents)
      media_.erase(removed.contents.get());
  } else if (change.type() == TabStripModelChange::kReplaced) {
    media_.erase(change.GetReplace()->old_contents.get());
  }
  NSString* preferred = [NSUserDefaults.standardUserDefaults stringForKey:@"MerlinShell.newTabPosition"];
  const bool adjacent = [preferred isEqualToString:@"adjacent"];
  if (change.type() == TabStripModelChange::kInserted &&
      (adjacent || [preferred isEqualToString:@"top"]) &&
      !SessionRestore::IsRestoring(browser_->GetProfile())) {
    auto* previous = selection.old_contents.get();
    for (const auto& inserted : change.GetInsert()->contents) {
      auto* contents = inserted.contents.get();
      if (!contents || !modal_browser::IsShellStartUrl(contents->GetVisibleURL()) ||
          contents->GetController().GetEntryCount() > 1 || contents->GetController().NeedsReload()) continue;
      // Not while the strip is still notifying its observers.
      content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
          [](base::WeakPtr<WindowState> state, base::WeakPtr<content::WebContents> moving,
             base::WeakPtr<content::WebContents> before, bool adjacent) {
            if (!state || !moving) return;
            auto* strip = state->browser()->GetTabStripModel();
            const int at = strip->GetIndexOfWebContents(moving.get());
            const int first = strip->IndexOfFirstNonPinnedTab();
            if (at < first || strip->GetTabGroupForTab(at) || strip->GetSplitForTab(at)) return;
            int to = first;
            if (adjacent) {
              const int prior = before ? strip->GetIndexOfWebContents(before.get()) : -1;
              if (prior < 0 || prior == at) return;
              int end = prior;
              if (const auto group = strip->GetTabGroupForTab(prior)) {
                while (end + 1 < strip->count() && strip->GetTabGroupForTab(end + 1) == group) ++end;
              } else if (const auto split = strip->GetSplitForTab(prior)) {
                while (end + 1 < strip->count() && strip->GetSplitForTab(end + 1) == split) ++end;
              }
              to = std::max(first, end + (at > end ? 1 : 0));
            }
            if (at != to && to < strip->count())
              strip->MoveWebContentsAt(at, to, /*select_after_move=*/false);
          }, weak_factory_.GetWeakPtr(), contents->GetWeakPtr(),
          previous ? previous->GetWeakPtr() : base::WeakPtr<content::WebContents>(), adjacent));
    }
  }
  auto* active = model->GetActiveWebContents();
  const bool active_changed = active != web_contents();
  if (active_changed) {
    Observe(active);
    scrolls_.Watch(active);
  } else if (change.type() == TabStripModelChange::kInserted && change.GetInsert()->contents.size() == 1) {
    ReadLinkWords(change.GetInsert()->contents.front().tab.get());
  }
  // The hold belongs to the tab it started in.
  if (painting_ && painting_.get() != web_contents()) StopHoldingStartPage();
  if (!web_contents()) navigation_from_start_ = 0;
  if (switcher) switcher->TabsChanged();
  // A collapsed group never hides the page on screen. Not while the strip is
  // still notifying its observers.
  auto_pip.TabsChanged();
  if (selection.active_tab_changed())
    content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
        [](base::WeakPtr<WindowState> state) {
          if (state) modal_browser::ExpandActiveGroup(state->browser()->GetTabStripModel());
        }, weak_factory_.GetWeakPtr()));
  // Adding background tabs to a normal page cannot affect the visibility
  // of the existing tabs. Checking the entire strip here makes bulk imports
  // quadratic. Leave split, activation and occlusion handling unchanged.
  if (!active_changed && change.type() == TabStripModelChange::kInserted &&
      model->GetActiveTab() && !model->GetActiveTab()->GetSplit()) {
    auto* window = browser_->GetWindow();
    if (window && window->IsVisible() && !window->IsMinimized()) {
      for (const auto& added : change.GetInsert()->contents) {
        if (added.contents && added.contents->GetVisibility() == content::Visibility::VISIBLE)
          added.contents->WasHidden();
      }
    }
  } else {
    SyncSplitVisibility();
  }
  // Adding, moving or closing a background tab leaves the page unchanged.
  if (active_changed) {
    edge_soon_.Stop();
    edge_after_scroll_.Stop();
    SampleEdgeSoon();
  }
  if (change.type() == TabStripModelChange::kSelectionOnly) {
    if (selection.old_tab) TabChanged(selection.old_tab.get());
    ActiveChanged();
    return;
  }
  // Deliver resolves dirty rows in final order. Only consecutive edits
  // within a single range can be represented as one splice. Other edits,
  // moves and group changes still fall back to a full snapshot.
  if (tab_splices && !all_tabs_dirty_) {
    using Kind = modal_browser::PendingTabSplice::Kind;
    if (change.type() == TabStripModelChange::kInserted &&
        change.GetInsert()->contents.size() == 1) {
      const auto& row = change.GetInsert()->contents.front();
      if (!pending_splice_.Record(Kind::kInsert, row.index, TabId(row.tab.get()), tab_ranges))
        return Changed();
      TabChanged(row.tab.get());
      if (active_changed && selection.old_tab) TabChanged(selection.old_tab.get());
      return;
    }
    if (change.type() == TabStripModelChange::kRemoved &&
        change.GetRemove()->contents.size() == 1) {
      const auto& row = change.GetRemove()->contents.front();
      if (!pending_splice_.Record(Kind::kRemove, row.index, TabId(row.tab.get()), tab_ranges))
        return Changed();
      dirty_tabs_.erase(row.tab->GetHandle());
      TabChanged(active_changed ? model->GetActiveTab() : nullptr);
      return;
    }
  }
  Changed();
}
// Both halves of a split are on screen. The window only hears about the
// active tab changing, and `:vsplit` makes the split after its new tab is
// active, so the page it was split from was left hidden (and stayed blank).
// `:only` hides the side that leaves the screen. Occluded pages are left to
// Chromium's occlusion tracking.
void WindowState::SyncSplitVisibility() {
  auto* strip = browser_->GetTabStripModel();
  const int active = strip->active_index();
  auto* window = browser_->GetWindow();
  // A minimized or hidden window shows nothing.
  if (active < 0 || !window || !window->IsVisible() || window->IsMinimized()) return;
  auto* selected = strip->GetActiveTab();
  const auto split = selected->GetSplit();
  for (auto* tab : *strip) {
    auto* contents = tab->GetContents();
    const bool shown = tab == selected || (split && tab->GetSplit() == split);
    const auto visibility = contents->GetVisibility();
    if (shown && visibility == content::Visibility::HIDDEN) contents->WasShown();
    else if (!shown && visibility == content::Visibility::VISIBLE) contents->WasHidden();
  }
}
void WindowState::ReadLinkWords(tabs::TabInterface* tab) {
  auto* strip = browser_->GetTabStripModel();
  auto* from = strip->GetOpenerOfTabAt(strip->GetIndexOfTab(tab));
  const GURL& url = tab->GetContents()->GetVisibleURL();
  if (!from || from != strip->GetActiveTab() || !url.SchemeIsHTTPOrHTTPS()) return;
  auto* page = from->GetContents();
  auto* frame = page->GetFocusedFrame() ? page->GetFocusedFrame() : page->GetPrimaryMainFrame();
  const auto address = base::WriteJson(base::Value(url.spec()));
  if (!frame || !frame->IsRenderFrameLive() || !address) return;
  // The link is still the one under the pointer. Only its own address counts:
  // a page can open something else from there.
  frame->ExecuteJavaScriptInIsolatedWorld(
      base::UTF8ToUTF16(base::StrCat({R"((url => {
        let link = null;
        for (let at = document; at;) {
          const over = [...at.querySelectorAll(':hover')].pop();
          link = over?.closest('a[href]') ?? link;
          at = over?.shadowRoot;
        }
        if (link?.href !== url) return '';
        const words = link.innerText || link.getAttribute('aria-label') || link.querySelector('img[alt]')?.alt || '';
        return words.trim().replace(/\s+/g, ' ').slice(0, 200);
      })()", *address, ")"})),
      base::BindOnce([](base::WeakPtr<WindowState> window, tabs::TabHandle handle, base::Value words) {
        if (!window || !handle.Get() || !words.is_string() || words.GetString().empty()) return;
        window->link_words_.emplace_back(handle, words.GetString());
        if (window->link_words_.size() > 16) window->link_words_.pop_front();
        window->TabChanged(handle.Get());
      }, weak_factory_.GetWeakPtr(), tab->GetHandle()),
      ISOLATED_WORLD_ID_CHROME_INTERNAL);
}
base::Value WindowState::Media(content::WebContents* contents) {
  using media_session::mojom::MediaPlaybackState;
  using media_session::mojom::MediaSessionAction;
  using media_session::mojom::MediaSessionInfo;
  auto* session = content::MediaSession::GetIfExists(contents);
  if (!session) return base::Value();
  auto& watch = media_[contents];
  if (!watch || !watch->connected())
    watch = std::make_unique<MediaWatch>(session, base::BindRepeating(&WindowState::Changed, weak_factory_.GetWeakPtr()));
  const auto info = session->GetMediaSessionInfoSync();
  // A session that has ended, or one only a page script can resume (a
  // transient sound, a muted autoplay), has nothing for the player.
  if (!info || info->state == MediaSessionInfo::SessionState::kInactive || !info->is_controllable) return base::Value();
  const auto& metadata = session->GetMediaSessionMetadata();
  const auto actions = session->GetMediaSessionActionsSync();
  const bool playing = info->playback_state == MediaPlaybackState::kPlaying;
  watch->Follow(session->GetMediaSessionPosition(), playing);
  Dict media = Dict()
      .Set("playing", playing)
      .Set("title", base::UTF16ToUTF8(metadata.title))
      .Set("artist", base::UTF16ToUTF8(metadata.artist))
      .Set("canNext", std::ranges::contains(actions, MediaSessionAction::kNextTrack))
      .Set("canPrevious", std::ranges::contains(actions, MediaSessionAction::kPreviousTrack));
  if (auto place = watch->place(std::ranges::contains(actions, MediaSessionAction::kSeekTo)); !place.is_none())
    media.Set("position", std::move(place));
  return base::Value(std::move(media));
}
bool WindowState::SharesTabs() {
  return browser_->GetType() == BrowserWindowInterface::TYPE_NORMAL &&
      !browser_->GetProfile()->IsOffTheRecord() && ShellFlag(@"MerlinShell.sharedTabs");
}

bool WindowState::IsSharedTab(int index) {
  auto* strip = browser_->GetTabStripModel();
  return strip->ContainsIndex(index) && CanShare(strip->GetTabAtIndex(index));
}

bool WindowState::CanShare(tabs::TabInterface* tab) {
  if (tab->IsPinned() || tab->GetSplit()) return false;
  auto* contents = tab->GetContents();
  return contents->GetVisibleURL().SchemeIsHTTPOrHTTPS() ||
      modal_browser::RestoredWebKitPage(contents).has_value();
}

Dict WindowState::DescribeTab(tabs::TabInterface* tab) {
  auto* contents = tab->GetContents();
  // The shell shows these, never its own reading of `url`: Chromium's
  // formatting hides user names and spoofed hosts, and its security state
  // knows about certificate errors the scheme can't show.
  auto shown = modal_browser::FormatShellDisplayUrl(contents->GetVisibleURL());
  const auto favicon_key = FaviconKey(contents);
  // DictValue uses a sorted vector. Append the common fields in key order.
  Dict entry;
  entry.reserve(24);
  entry.Set("audible", contents->IsCurrentlyAudible());
  entry.Set("bookmarked", modal_browser::IsPageBookmarked(contents));
  entry.Set("canGoBack", contents->GetController().CanGoBack());
  entry.Set("canGoForward", contents->GetController().CanGoForward());
  entry.Set("crashed", contents->IsCrashed());
  entry.Set("discarded", contents->WasDiscarded());
  entry.Set("displayHost", std::move(shown.host));
  entry.Set("displayUrl", std::move(shown.url));
  entry.Set("favicon", favicon_key);
  entry.Set("id", TabId(tab));
  entry.Set("loading", contents->IsLoading());
  entry.Set("muted", contents->IsAudioMuted());
  entry.Set("pinned", tab->IsPinned());
  entry.Set("security", modal_browser::ShellSecurityState(contents));
  entry.Set("start", ShowsStartPage(contents));
  entry.Set("title", base::UTF16ToUTF8(contents->GetTitle()));
  entry.Set("url", contents->GetVisibleURL().spec());
  if (modal_browser::IsDeferredTab(contents)) entry.Set("deferredLoad", true);
  if (modal_browser::TabHasMerlinPeek(tab)) entry.Set("peek", true);
  if (const auto hidden = merlin_adblock::HiddenOn(browser_->GetProfile()->GetPrefs(),
          merlin_adblock::HiddenSite(contents->GetLastCommittedURL())); !hidden.empty())
    entry.Set("hidden", static_cast<int>(hidden.size()));
  if (const auto look = merlin_adblock::LookOf(browser_->GetProfile()->GetPrefs(),
          merlin_adblock::HiddenSite(contents->GetLastCommittedURL())); !look.plain())
    entry.Set("look", merlin_adblock::LookValue(look));
  if (auto* unit = resource_coordinator::TabLifecycleUnitExternal::FromWebContents(contents))
    entry.Set("keepAwake", !unit->IsAutoDiscardable());
  if (auto media = Media(contents); !media.is_none()) entry.Set("media", std::move(media));
  const bool films = CaptureIndicator()->IsCapturingVideo(contents), hears = CaptureIndicator()->IsCapturingAudio(contents);
  if (films || hears) {
    namespace capture = shell::tab_capture;
    entry.Set("capture", films && hears ? capture::kBoth : films ? capture::kCamera : capture::kMicrophone);
  }
  if (const auto words = std::ranges::find(link_words_, tab->GetHandle(), [](const auto& link) { return link.first; });
      words != link_words_.end())
    entry.Set("linkText", words->second);
  if (const auto* zoom = zoom::ZoomController::FromWebContents(contents))
    entry.Set("zoom", Dict().Set("percent", zoom->GetZoomPercent()).Set("default", zoom->IsAtDefaultZoom()));
  if (const auto group = tab->GetGroup()) entry.Set("group", modal_browser::GroupKey(*group));
  // Every split, not only the one on screen, so the tabs can show each as one piece.
  if (const auto split = tab->GetSplit()) entry.Set("split", split->ToString());
  if (auto color = SiteColor(contents, favicon_key, icon_colors_); !color.empty()) entry.Set("color", std::move(color));
  if (const auto edge = modal_browser::PageEdgeColor::Get(contents)) entry.Set("surface", HexColor(*edge));
  if (const auto* identity = modal_browser::PageIdentity::FromWebContents(contents)) {
    if (identity->user_initiated()) entry.Set("userInitiated", true);
    if (identity->opened()) entry.Set("opened", identity->opened());
  }
  if (auto space = modal_browser::GetTabSpace(contents); !space.empty()) entry.Set("space", std::move(space));
  if (const auto restored = modal_browser::RestoredWebKitPage(contents))
    entry.Set("restoreInWebKit", Dict().Set("url", restored->url.spec()).Set("title", base::UTF16ToUTF8(restored->title)));
  return entry;
}

Dict WindowState::Snapshot(const std::vector<int>* changed) {
  TRACE_EVENT("browser", "Merlin.Shell.Snapshot", "rows",
              changed ? static_cast<int>(changed->size()) : browser_->GetTabStripModel()->count());
  auto* strip = browser_->GetTabStripModel();
  List tabs;
  tabs.reserve(changed ? changed->size() : strip->count());
  List groups = modal_browser::GroupsSnapshot(strip);
  if (changed) {
    for (int i : *changed) tabs.Append(DescribeTab(strip->GetTabAtIndex(i)));
  } else if (!SharesTabs()) {
    // Indexed lookups start from the root of the collection tree each time.
    for (auto* tab : *strip) tabs.Append(DescribeTab(tab));
  } else {
    struct SharedTab {
      raw_ptr<WindowState> owner;
      raw_ptr<tabs::TabInterface> tab;
      bool ordered = false;
      bool appended = false;
    };
    std::map<std::string, SharedTab> shared_tabs;
    std::vector<decltype(shared_tabs)::iterator> discovered;
    // Map nodes stay stable until this snapshot is complete. Record each
    // group's native order once, skipping tabs that stay in their own window.
    using Group = std::pair<WindowState*, tab_groups::TabGroupId>;
    std::map<Group, std::vector<SharedTab*>> members;
    for (const auto& [id, peer] : GetRegistry().windows) {
      if (!peer->SharesTabs() || peer->browser()->GetProfile() != browser_->GetProfile())
        continue;
      auto* peer_strip = peer->browser()->GetTabStripModel();
      for (auto* tab : *peer_strip) {
        if (!CanShare(tab)) {
          if (peer.get() == this) tabs.Append(DescribeTab(tab));
          continue;
        }
        auto it = shared_tabs.emplace(TabId(tab), SharedTab{peer.get(), tab}).first;
        discovered.push_back(it);
        if (const auto group = tab->GetGroup())
          members[{peer.get(), *group}].push_back(&it->second);
      }
      if (peer.get() != this) {
        auto peer_groups = modal_browser::GroupsSnapshot(peer_strip);
        for (auto& group : peer_groups)
          groups.Append(std::move(group));
      }
    }
    auto& order = GetRegistry().shared_orders[browser_->GetProfile()];
    std::erase_if(order, [&](const auto& id) {
      auto found = shared_tabs.find(id);
      if (found == shared_tabs.end()) return true;
      found->second.ordered = true;
      return false;
    });
    for (auto it : discovered) {
      if (!it->second.ordered) order.push_back(it->first);
    }
    // Keep each native group contiguous in the shared strip, even if it was
    // assembled from tabs that previously sat far apart.
    for (const auto& id : order) {
      auto& shared = shared_tabs.at(id);
      if (shared.appended) continue;
      auto* owner = shared.owner.get();
      const auto group = shared.tab->GetGroup();
      auto append = [&](SharedTab& member) {
        member.appended = true;
        auto value = owner->DescribeTab(member.tab);
        if (owner != this) value.Set("sharedFrom", WindowId(owner->browser()));
        tabs.Append(std::move(value));
      };
      if (!group) {
        append(shared);
        continue;
      }
      for (auto* member : members.at({owner, *group})) append(*member);
    }
  }
  std::erase_if(media_, [](const auto& watch) { return !watch.second->connected(); });
  // Keep the live icons even in a strip larger than the spare cache. Clearing
  // the whole map would repeat bitmap analysis on every subsequent snapshot.
  if (icon_colors_.size() > static_cast<size_t>(strip->count()) + 256) {
    std::set<std::string> live;
    for (auto* tab : *strip) live.insert(FaviconKey(tab->GetContents()));
    std::erase_if(icon_colors_, [&](const auto& entry) { return !live.contains(entry.first); });
  }
  // Running downloads and the most recent others; the Library asks for all
  // of them with downloads.list. The history can hold thousands.
  if (!recent_downloads_)
    recent_downloads_ = modal_browser::MerlinDownloadsList(browser_->GetProfile(), 10, &recent_download_ids_);
  Dict appearance = browser_->GetProfile()->GetPrefs()->GetDict("merlin.shell.appearance").Clone();
  if (!appearance.FindString("mode")) appearance.Set("mode", "system");
  if (!appearance.FindString("accent")) appearance.Set("accent", "fern");  // Sage, the default workspace colour.
  if (!appearance.FindBool("reduceMotion")) appearance.Set("reduceMotion", false);
  // What Chromium draws in the floating video follows the same setting.
  modal_browser::SpringAnimation::SetReduced(*appearance.FindBool("reduceMotion"));
  base::Value split;
  if (const int active = strip->active_index(); active >= 0) {
    if (const auto id = strip->GetSplitForTab(active)) {
      List members;
      for (auto* member : strip->GetSplitData(*id)->ListTabs()) members.Append(TabId(member));
      const auto* visual = strip->GetSplitData(*id)->visual_data();
      split = base::Value(Dict().Set("tabs", std::move(members))
          .Set("layout", visual->split_layout() == split_tabs::SplitTabLayout::kStacked ? "stacked" : "sideBySide")
          .Set("ratio", visual->split_ratio()));
    }
  }
  auto* controller = modal_browser::ModalBrowserController::From(browser_);
  return Dict().Set("session", GetRegistry().session).Set("windowId", WindowId(browser_))
    .Set("revision", revision_).Set("private", browser_->GetProfile()->IsOffTheRecord())
    // Which space data the window holds: its spaces with that data show here
    // (merlin_space_windows.h).
    .Set("data", browser_->GetProfile()->IsOffTheRecord() ? std::string() : modal_browser::SpaceDataId(browser_->GetProfile()))
    .Set("privateData", browser_->GetProfile()->IsOffTheRecord() ? modal_browser::SpaceDataId(browser_->GetProfile()) : std::string())
    .Set("kind", browser_->GetType() == BrowserWindowInterface::TYPE_POPUP ? "popup" : "normal")
    .Set("onboarding", onboarding)
    .Set("bookmarkRevision", bookmark_revision_)
    .Set("toolbarHidden", toolbar_hidden)
    .Set("extensions", pins_->State(strip->GetActiveWebContents()))
    .Set("extensionPopup", modal_browser::ShellExtensionPopupState(browser_))
    .Set("tabs", std::move(tabs)).Set("groups", std::move(groups))
    .Set("peek", modal_browser::MerlinPeekState(browser_))
    .Set("activeTabId", strip->active_index() >= 0 ? base::Value(TabId(strip->GetTabAtIndex(strip->active_index()))) : base::Value())
    .Set("downloads", recent_downloads_->Clone()).Set("prompt", prompts.empty() ? base::Value() : base::Value(prompts.front().description.Clone()))
    .Set("appearance", std::move(appearance)).Set("find", find.Clone()).Set("split", std::move(split))
    .Set("switcher", switcher ? switcher->State() : base::Value())
    // A page in fullscreen (HTML video, a PDF, a game) fills the window
    // alone, as in Chrome; browser fullscreen (Control-Command-F) keeps the
    // tabs and toolbar.
    .Set("fullscreen", ExclusiveAccessManager::From(browser_)->fullscreen_controller()->IsWindowFullscreenForTabOrPending())
    .Set("access", access.Clone())
    .Set("modal", controller ? controller->ShellModalState() : Dict().Set("mode", "Normal").Set("pending", "").Set("message", ""));
}
void WindowState::Suggest(const std::string& query, const std::string& text, bool prevent_inline) {
  if (!suggestions) {
    // Owned here, so the callback never outlives this window.
    suggestions = std::make_unique<modal_browser::MerlinSuggestions>(browser_->GetProfile(),
        base::BindRepeating(&WindowState::OnSuggestions, base::Unretained(this)));
  }
  auto* contents = browser_->GetTabStripModel()->GetActiveWebContents();
  // The native Start page has no renderer. The first meaningful draft can
  // overlap typing with an unassigned spare. No URL is sent to the spare.
  if (text.size() >= 3 &&
      (text.find_first_of("./") != std::string::npos ||
       (base::FeatureList::IsEnabled(kMerlinEarlyAddressIntent) &&
        text.find_first_not_of(" \t\r\n") != std::string::npos)) &&
      base::FeatureList::IsEnabled(kMerlinWarmAddressSpare)) {
    MaybeWarmStart(contents, base::Seconds(10));
  }
  suggestions->SetTarget(contents);
  suggest_query = query;
  suggestions->Query(base::UTF8ToUTF16(text), prevent_inline);
}
// Sends `results` to the field that asked, in `window` or, when that is empty,
// the one for the compact window, which belongs to none.
void SendSuggestions(const std::string& window, const std::string& query,
                     const std::vector<modal_browser::MerlinSuggestions::Suggestion>& results) {
  using Kind = modal_browser::MerlinSuggestions::Kind;
  List items;
  for (const auto& s : results) {
    items.Append(Dict().Set("kind", s.kind == Kind::kSearch ? "search" : s.kind == Kind::kTab ? "tab" : "url")
        .Set("title", base::UTF16ToUTF8(s.title)).Set("detail", base::UTF16ToUTF8(s.detail))
        .Set("url", s.destination.spec()).Set("completion", base::UTF16ToUTF8(s.inline_completion))
        .Set("default", s.is_default));
  }
  // Results can arrive inside Query(); never re-enter the shell during its call.
  content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
      [](Dict event) { GetRegistry().Emit(std::move(event)); },
      Dict().Set("type", "omnibox.results").Set("windowId", window)
          .Set("queryId", query).Set("items", std::move(items))));
}
void WindowState::OnSuggestions(const std::vector<modal_browser::MerlinSuggestions::Suggestion>& results) {
  SendSuggestions(WindowId(browser_), suggest_query, results);
}
// Suggests for the compact window's field, over whatever app is in front. It
// lasts while there is something typed there, and no longer than its profile.
class CompactSuggestions : public ProfileObserver {
 public:
  static void Suggest(Profile* profile, const std::string& query, const std::string& text, bool prevent_inline) {
    static base::NoDestructor<std::unique_ptr<CompactSuggestions>> current;
    if (text.empty() || !profile) return current->reset();
    if (!*current || (*current)->profile_ != profile) {
      current->reset();
      *current = std::make_unique<CompactSuggestions>(profile, base::BindRepeating([] { current->reset(); }));
    }
    (*current)->query_ = query;
    (*current)->suggestions_->Query(base::UTF8ToUTF16(text), prevent_inline);
  }
  CompactSuggestions(Profile* profile, base::RepeatingClosure end) : profile_(profile), end_(std::move(end)) {
    // Owned here, so the callback never outlives this.
    suggestions_ = std::make_unique<modal_browser::MerlinSuggestions>(profile, base::BindRepeating(
        [](CompactSuggestions* self, const std::vector<modal_browser::MerlinSuggestions::Suggestion>& results) {
          SendSuggestions(std::string(), self->query_, results);
        }, base::Unretained(this)));
    observation_.Observe(profile);
  }
  ~CompactSuggestions() override = default;

 private:
  // ProfileObserver:
  void OnProfileWillBeDestroyed(Profile*) override { base::RepeatingClosure(end_).Run(); }

  const raw_ptr<Profile> profile_;
  base::RepeatingClosure end_;
  std::string query_;
  std::unique_ptr<modal_browser::MerlinSuggestions> suggestions_;
  base::ScopedObservation<Profile, ProfileObserver> observation_{this};
};
bool WindowState::OpenSuggestion(const std::string& query, size_t index, const std::string* url, bool new_tab,
                                 bool again) {
  if (!suggestions || query != suggest_query || index >= suggestions->results().size()) return false;
  auto choice = suggestions->results()[index];
  if (url && choice.destination.spec() != *url) return false;
  if (!modal_browser::MerlinSuggestions::IsOpenable(choice.destination)) return false;
  suggestions->Opened(choice.destination);
  suggestions->Stop();
  auto* contents = browser_->GetTabStripModel()->GetActiveWebContents();
  const auto disposition = choice.kind == modal_browser::MerlinSuggestions::Kind::kTab && !again
      ? WindowOpenDisposition::kSwitchToTab
      : new_tab || !contents ? WindowOpenDisposition::kNewForegroundTab : WindowOpenDisposition::kCurrentTab;
  content::OpenURLParams params(choice.destination, content::Referrer(), disposition, choice.transition,
                                /*is_renderer_initiated=*/false);
  // Opening can switch or close tabs; nothing touches `choice` afterwards.
  if (contents) contents->OpenURL(params, /*navigation_handle_callback=*/{});
  else chrome::AddTabAt(browser_, choice.destination, -1, true);
  return true;
}
WindowState* FindWindow(const char* id) {
  auto& windows = GetRegistry().windows;
  auto it = windows.find(id ? id : "");
  return it == windows.end() ? nullptr : it->second.get();
}
int FindTab(TabStripModel* strip, const std::string* id) {
  int raw;
  if (!id || !base::StringToInt(*id, &raw) || base::NumberToString(raw) != *id)
    return TabStripModel::kNoTab;
  // A handle can outlive a close or move. Only accept it in this strip.
  return strip->GetIndexOfTab(tabs::TabHandle(raw).Get());
}
// Moves a split view's tabs together, so it stays a split, to just before
// the tab at `before` (-1: the end). A place inside another split becomes
// that split's start: Chromium never lets a move break a split apart. The
// split joins a group when it lands between two of the group's tabs, and
// stays in its own when it lands beside one of them.
void MoveSplit(TabStripModel* strip, split_tabs::SplitTabId split, int before) {
  std::vector<tabs::TabInterface*> others;
  int first = -1;
  for (int i = 0; i < strip->count(); ++i) {
    auto* tab = strip->GetTabAtIndex(i);
    if (tab->GetSplit() == split) {
      if (first < 0) first = i;
    } else {
      others.push_back(tab);
    }
  }
  if (first < 0) return;
  tabs::TabInterface* target = before >= 0 ? strip->GetTabAtIndex(before) : nullptr;
  if (target && target->GetSplit() == split) return;
  if (target) {
    if (const auto other = target->GetSplit()) {
      for (int i = 0; i < strip->count(); ++i) {
        if (strip->GetTabAtIndex(i)->GetSplit() == other) { target = strip->GetTabAtIndex(i); break; }
      }
    }
  }
  // The index among the tabs that stay put, which is what MoveSplitTo counts.
  int to = static_cast<int>(others.size());
  for (size_t i = 0; target && i < others.size(); ++i) {
    if (others[i] == target) { to = static_cast<int>(i); break; }
  }
  const auto group_of = [](tabs::TabInterface* tab) {
    return tab ? tab->GetGroup() : std::optional<tab_groups::TabGroupId>();
  };
  const auto left = group_of(to > 0 ? others[to - 1] : nullptr);
  const auto right = group_of(to < static_cast<int>(others.size()) ? others[to] : nullptr);
  const auto own = strip->GetTabAtIndex(first)->GetGroup();
  std::optional<tab_groups::TabGroupId> group;
  if (left && left == right) group = left;
  else if (own && (left == own || right == own)) group = own;
  strip->MoveSplitTo(split, to, strip->IsTabPinned(first), group);
}
GURL ResolveAddress(Profile* profile, const std::string& text) {
  if (text.empty()) return GURL();
  if (auto internal = modal_browser::MerlinInternalUrl(base::UTF8ToUTF16(text)); internal.is_valid()) return internal;
  AutocompleteMatch match;
  AutocompleteClassifierFactory::GetForProfile(profile)->Classify(
      base::UTF8ToUTF16(text), false, false, metrics::OmniboxEventProto::OTHER, &match, nullptr);
  const auto& url = match.destination_url;
  // Address input must not execute script or invoke arbitrary external handlers.
  return url.SchemeIsHTTPOrHTTPS() || url.SchemeIs("chrome") || url == GURL("about:blank") ? url : GURL();
}
char* Call(const char* window, const char* method, const char* json) {
  if (!content::BrowserThread::CurrentlyOn(content::BrowserThread::UI)) return Error("Engine call requires the browser UI thread");
  if (!Enabled()) return Error("React shell host is not enabled");
  if (!method || !json || strlen(json) > 64 * 1024) return Error("Invalid engine request");
  const auto args = base::JSONReader::ReadDict(json, base::JSON_PARSE_RFC);
  if (!args) return Error("Expected an argument object");
  const std::string name(method);
  if (name == shell::method::kApplicationWindows) {
    List ids;
    for (const auto& [id, _] : GetRegistry().windows) ids.Append(id);
    return Ok(base::Value(std::move(ids)));
  }
  auto* state = FindWindow(window);
  if (name == shell::method::kWindowsOpenCompact) {
    // From any app, with or without a window of Merlin's open.
    auto* beside = state ? state->browser() : nullptr;
    const auto* text = args->FindString("text");
    auto* profile = modal_browser::CompactProfile(beside);
    const GURL url = text && profile ? ResolveAddress(profile, *text) : GURL();
    if (!url.is_valid()) return Error("Enter an address or something to search for");
    CompactSuggestions::Suggest(nullptr, std::string(), std::string(), false);
    modal_browser::OpenCompactWindow(beside, url);
    return Ok();
  }
  if (name == shell::method::kWindowsSuggestCompact) {
    // The same, as it is typed: answered by `omnibox.results` for no window.
    const auto* query = args->FindString("queryId");
    const auto* text = args->FindString("text");
    const auto prevent = args->FindBool("preventInline");
    if (!ValidToken(query) || !text || text->size() > 4096 || !prevent) return Error("Invalid suggestion request");
    CompactSuggestions::Suggest(modal_browser::CompactProfile(state ? state->browser() : nullptr), *query, *text, *prevent);
    return Ok();
  }
  if (!state) return Error("Browser window has closed");
  auto* browser = state->browser();
  auto* strip = browser->GetTabStripModel();
  if (name == shell::method::kWindowSnapshot) {
    if (args->FindBool("tabUpdates").value_or(false)) {
      state->tab_updates = true;
      state->tab_splices = args->FindBool("tabSplices").value_or(false);
      state->tab_ranges = args->FindBool("tabRanges").value_or(false);
    }
    return Ok(base::Value(state->Snapshot()));
  }
  if (name == shell::method::kSetupFinish) {
    if (!state->onboarding) return Error("Setup is not open");
    auto* prefs = browser->GetProfile()->GetPrefs();
    prefs->SetString("merlin.voyager", "done");
    prefs->ClearPref("merlin.shell.imported_history");
    state->onboarding = false;
    state->Changed();
    return Ok();
  }
  if (name == shell::method::kSetupImportBatch) {
    auto* profile = browser->GetProfile();
    const auto* category = args->FindString("category");
    // Another browser's spaces can come at any time. The rest is for setup.
    const bool bringing_spaces = args->FindBool("spaces").value_or(false) && category && *category != "history";
    if (profile->IsOffTheRecord() || (!state->onboarding && !bringing_spaces))
      return Error("Import needs a regular Merlin profile");
    const auto* entries = args->FindList("entries");
    if (!category || (*category != "tabs" && *category != "bookmarks" && *category != "history") ||
        !entries || entries->size() > 20) return Error("Invalid import batch");
    auto* bookmarks = BookmarkModelFactory::GetForBrowserContext(profile);
    if (*category == "bookmarks" && (!bookmarks || !bookmarks->loaded()))
      return Error("Merlin’s bookmarks are still loading. Try again.");
    auto* history_service = *category == "history"
        ? HistoryServiceFactory::GetForProfile(profile, ServiceAccessType::EXPLICIT_ACCESS)
        : nullptr;
    if (*category == "history" && !history_service) return Error("Merlin history is unavailable");
    std::unique_ptr<ScopedDictPrefUpdate> journal;
    if (history_service) journal = std::make_unique<ScopedDictPrefUpdate>(
        profile->GetPrefs(), "merlin.shell.imported_history");
    history::URLRows visits;
    // Pinning a tab changes indices. Handles stay valid across reordering.
    // A page may be open in several spaces, once in each.
    std::map<std::pair<std::string, GURL>, tabs::TabHandle> open_tabs;
    if (*category == "tabs") {
      for (auto* tab : *strip) {
        open_tabs.try_emplace({modal_browser::GetTabSpace(tab->GetContents()), tab->GetContents()->GetVisibleURL()},
                              tab->GetHandle());
      }
    }
    int added = 0;
    for (const auto& value : *entries) {
      const auto* entry = value.GetIfDict();
      if (!entry) continue;
      const auto* spec = entry->FindString("url");
      const GURL url(spec ? *spec : "");
      if (!url.is_valid() || !url.SchemeIsHTTPOrHTTPS() || url.has_username() || url.has_password()) continue;
      const auto* imported_title = entry->FindString("title");
      const auto title = base::UTF8ToUTF16(imported_title && !imported_title->empty() ? *imported_title : url.host());
      if (*category == "bookmarks") {
        const bookmarks::BookmarkNode* parent = bookmarks->other_node();
        if (const auto* folders = entry->FindList("folders")) {
          for (const auto& part : *folders) {
            if (!part.is_string() || part.GetString().empty()) continue;
            const auto folder = base::UTF8ToUTF16(part.GetString());
            const bookmarks::BookmarkNode* next = nullptr;
            for (const auto& child : parent->children()) {
              if (child->is_folder() && child->GetTitle() == folder) {
                next = child.get();
                break;
              }
            }
            parent = next ? next : bookmarks->AddFolder(parent, parent->children().size(), folder);
          }
        }
        const auto existing = bookmarks->GetNodesByURL(url);
        if (std::ranges::any_of(existing, [parent](const auto& node) { return node->parent() == parent; })) continue;
        bookmarks->AddURL(parent, parent->children().size(), title, url);
        ++added;
      } else if (*category == "tabs") {
        const bool pinned = entry->FindBool("pinned").value_or(false);
        // Another browser's space becomes one of Merlin's, and its folders
        // become closed groups there (onboarding_import.rs).
        const auto* into = entry->FindString("space");
        const std::string space = into && modal_browser::IsSpaceId(*into) ? *into : std::string();
        const std::pair<std::string, GURL> where(space, url);
        // For no space in particular, open in any of them is open.
        const auto found = space.empty()
            ? std::ranges::find_if(open_tabs, [&url](const auto& open) { return open.first.second == url; })
            : open_tabs.find(where);
        if (found != open_tabs.end()) {
          if (auto* tab = found->second.Get()) {
            if (pinned && !tab->IsPinned()) {
              const int existing = strip->GetIndexOfTab(tab);
              if (existing != TabStripModel::kNoTab) { strip->SetTabPinned(existing, true); ++added; }
            }
            continue;
          }
        }
        if (auto* contents = modal_browser::AddDeferredTab(browser, url, title, pinned)) {
          if (!space.empty()) modal_browser::SetTabSpace(contents, space);
          if (auto* tab = tabs::TabInterface::MaybeGetFromContents(contents)) {
            open_tabs.insert_or_assign(where, tab->GetHandle());
            const auto* folder = entry->FindString("group");
            const int at = strip->GetIndexOfTab(tab);
            if (folder && !folder->empty() && folder->size() <= 200 && !pinned && at != TabStripModel::kNoTab) {
              std::optional<tab_groups::TabGroupId> group;
              for (int i = 0; i < strip->count() && !group; ++i) {
                if (i != at && strip->GetTabGroupForTab(i) && modal_browser::GroupTitle(strip, i) == *folder &&
                    modal_browser::GetTabSpace(strip->GetWebContentsAt(i)) == space)
                  group = strip->GetTabGroupForTab(i);
              }
              const bool made = !group;
              if (modal_browser::GroupTab(strip, at, group, *folder).empty() && made) {
                if (const auto created = strip->GetTabGroupForTab(strip->GetIndexOfTab(tab)))
                  modal_browser::UpdateGroup(strip, *created, std::nullopt, std::nullopt, /*collapsed=*/true);
              }
            }
          }
          ++added;
        }
      } else if (history_service) {
        const auto time = base::Time::FromSecondsSinceUnixEpoch(entry->FindDouble("time").value_or(0));
        if (time < base::Time::Now() - base::Days(90) || time > base::Time::Now() + base::Days(1)) continue;
        const auto key = base::NumberToString(base::PersistentHash(url.spec()));
        const double stamp = time.InSecondsFSinceUnixEpoch();
        if (journal->Get().FindDouble(key).value_or(0) >= stamp) continue;
        journal->Get().Set(key, stamp);
        auto& row = visits.emplace_back(url);
        row.set_title(title);
        row.set_last_visit(time);
        row.set_visit_count(std::clamp(entry->FindInt("visits").value_or(1), 1, 1000000));
        ++added;
      }
    }
    if (!visits.empty()) history_service->AddPagesWithDetails(visits, history::SOURCE_OS_MIGRATION_IMPORTED);
    return Ok(base::Value(added));
  }
  if (name == shell::method::kShellReport) {
    // The interface showed its first snapshot, or its error boundary caught
    // a failure. Logged, so a report or a crash log has it.
    const auto* report = args->FindString("state");
    const auto* message = args->FindString("message");
    const auto* stack = args->FindString("stack");
    if (!report || (message && message->size() > 4096) || (stack && stack->size() > 32 * 1024))
      return Error("Invalid interface report");
    if (*report == shell::shell_report::kReady) {
      ++state->shell_ready;
      state->MaybeWarmLaunch();
    } else if (*report == shell::shell_report::kFailed) {
      ++state->shell_failures;
      state->shell_last_error = message ? *message : std::string();
      LOG(ERROR) << "Merlin's interface failed in window " << window << ": " << state->shell_last_error
                 << (stack && !stack->empty() ? "\n" + *stack : std::string());
    } else {
      return Error("Invalid interface report");
    }
    return Ok();
  }
  if (name == shell::method::kShellReloadWindow) {
    // "Reload Interface": a new React root for this window, after this call
    // has returned to the root it replaces. The tabs stay as they are.
    content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce([](std::string id) {
      if (auto* state = FindWindow(id.c_str())) modal_browser::RemountReactShell(state->browser());
    }, std::string(window)));
    return Ok();
  }
  if (const auto* request = args->FindString("requestId")) {
    // Requests answer with a "reply" event after this call returns, so a
    // synchronous answer never re-enters the shell during its own call.
    if (request->empty() || request->size() > 64 ||
        !std::all_of(request->begin(), request->end(), [](char c) {
          return base::IsAsciiAlphaNumeric(c) || c == '-' || c == '_';
        }))
      return Error("Invalid request ID");
    auto reply = base::BindOnce([](std::string window_id, std::string request_id,
                                   modal_browser::ShellServiceResult result) {
      Dict event = Dict().Set("type", "reply").Set("windowId", window_id)
          .Set("requestId", request_id).Set("ok", result.error.empty());
      if (result.error.empty()) event.Set("value", std::move(result.value));
      else event.Set("error", result.error);
      content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
          [](Dict event) { GetRegistry().Emit(std::move(event)); }, std::move(event)));
    }, WindowId(browser), *request);
    if (!modal_browser::RunShellService(browser, name, *args, std::move(reply)))
      return Error("Unsupported engine request");
    return Ok();
  }
  if (name == shell::method::kTabsThumbnail) {
    const int at = FindTab(strip, args->FindString("tabId"));
    if (at < 0) return Error("Tab has closed or belongs to another window");
    return Ok(modal_browser::TabSwitcher::Thumbnail(strip->GetTabAtIndex(at)));
  }
  if (name == shell::method::kSwitcherChoose) {
    const auto index = args->FindInt("index");
    if (!index) return Error("Invalid tab choice");
    state->switcher->CommitIndex(*index);
    return Ok();
  }
  if (name == shell::method::kSwitcherCancel) {
    state->switcher->Cancel();
    return Ok();
  }
  if (name == shell::method::kOmniboxQuery) {
    const auto* query = args->FindString("queryId");
    const auto* text = args->FindString("text");
    const auto prevent = args->FindBool("preventInline");
    if (!ValidToken(query) || !text || text->size() > 4096 || !prevent) return Error("Invalid suggestion request");
    state->Suggest(*query, *text, *prevent);
    return Ok();
  }
  if (name == shell::method::kOmniboxStop) {
    if (state->suggestions) state->suggestions->Stop();
    return Ok();
  }
  if (name == shell::method::kOmniboxOpen) {
    const auto* query = args->FindString("queryId");
    const auto index = args->FindInt("index");
    const auto* url = args->FindString("url");
    const auto new_tab = args->FindBool("newTab");
    if (!ValidToken(query) || !index || *index < 0 || !url || url->size() > 8192 || !new_tab)
      return Error("Invalid suggestion");
    return state->OpenSuggestion(*query, static_cast<size_t>(*index), url, *new_tab,
                                 args->FindBool("again").value_or(false)) ? Ok()
        : Error("The suggestions changed; choose one again");
  }
  if (name == shell::method::kOmniboxEnter) {
    // Enter opens the top suggestion when the field still shows it, so a
    // page readied for it is used. As in Ardia, that may be an open tab,
    // which it switches to: the highlighted row is what Enter does.
    const auto* query = args->FindString("queryId");
    const auto* text = args->FindString("text");
    const auto new_tab = args->FindBool("newTab");
    if (!text || text->size() > 4096 || !new_tab) return Error("Invalid address");
    if (state->suggestions && ValidToken(query) && *query == state->suggest_query) {
      const auto& results = state->suggestions->results();
      if (const auto* top = state->suggestions->DefaultFor(base::UTF8ToUTF16(*text)); top && !results.empty() &&
          top == &results.front() &&
          state->OpenSuggestion(*query, 0, /*url=*/nullptr, *new_tab, args->FindBool("again").value_or(false)))
        return Ok();
    }
    const GURL url = ResolveAddress(browser->GetProfile(), *text);
    if (!url.is_valid()) return Error("This address cannot be opened");
    if (state->suggestions) state->suggestions->Stop();
    auto* contents = strip->GetActiveWebContents();
    if (*new_tab || !contents) chrome::AddTabAt(browser, url, -1, true);
    else contents->GetController().LoadURL(url, content::Referrer(), ui::PAGE_TRANSITION_TYPED, std::string());
    return Ok();
  }
  if (name == shell::method::kSiteInfo) {
    // The active page's security and blocking, as a popover by the address.
    modal_browser::ShowShellSiteInfo(browser);
    return Ok();
  }
  if (name == shell::method::kPeekClose || name == shell::method::kPeekPromote) {
    if (name == shell::method::kPeekClose) modal_browser::CloseMerlinPeek(browser);
    else modal_browser::PromoteMerlinPeek(browser);
    return Ok();
  }
  if (base::StartsWith(name, "groups.")) {
    const auto* key = args->FindString("groupId");
    const auto group = key ? modal_browser::FindGroup(strip, *key) : std::nullopt;
    if (!group) return Error("That group has closed");
    if (name == shell::method::kGroupsUngroup) modal_browser::UngroupAll(strip, *group);
    else if (name == shell::method::kGroupsClose) modal_browser::CloseGroup(strip, *group);
    else if (name == shell::method::kGroupsUpdate) {
      std::optional<std::string> title;
      if (const auto* value = args->FindString("title")) title = *value;
      std::optional<tab_groups::TabGroupColorId> color;
      if (const auto* value = args->FindString("color")) {
        color = modal_browser::ParseGroupColor(*value);
        if (!color) return Error("Unknown group colour");
      }
      const std::string error = modal_browser::UpdateGroup(strip, *group, title, color, args->FindBool("collapsed"));
      if (!error.empty()) return Error(error.c_str());
    } else return Error("Unsupported engine method");
    return Ok();
  }
  if (name == shell::method::kExtensionsClosePopup) {
    modal_browser::CloseShellExtensionPopup(browser);
    return Ok();
  }
  if (name == shell::method::kAccessSeen) {
    // The shell has put on screen what the page has taken over, so that
    // Chromium's own bubble doesn't have to (SetShellAccess).
    const auto times = args->FindDouble("times");
    if (!times || !(*times >= 0 && *times <= state->access_times)) return Error("Invalid access notice");
    state->access_said = std::max(state->access_said, static_cast<int>(*times));
    return Ok();
  }
  if (name == shell::method::kAccessLeave) {
    // The page gives back the screen, the pointer and the keyboard, as for
    // Escape. Once this call is over: the window changes size as it does.
    content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce([](std::string id) {
      if (auto* state = FindWindow(id.c_str())) ExclusiveAccessManager::From(state->browser())->ExitExclusiveAccess();
    }, std::string(window)));
    return Ok();
  }
  if (name == shell::method::kFindClose) {
    FindBarController::From(browser)->EndFindSession(find_in_page::SelectionAction::kKeep, find_in_page::ResultAction::kKeep);
    return Ok();
  }
  if (name == shell::method::kTabsCreate) {
    const auto* url = args->FindString("url");
    GURL destination("about:blank");
    if (url && !url->empty()) destination = ResolveAddress(browser->GetProfile(), *url);
    if (!destination.is_valid()) return Error("This address cannot be opened");
    if (args->FindBool("peek").value_or(false)) {
      if (!destination.SchemeIsHTTPOrHTTPS() || !modal_browser::OpenMerlinPeek(browser, destination))
        return Error("This link couldn’t open in Peek");
      return Ok();
    }
    if ((!url || url->empty()) && !args->FindString("opener") &&
        modal_browser::AddShellStartTab(browser))
      return Ok();
    const int opener = FindTab(strip, args->FindString("opener"));
    auto group = opener < 0 ? std::nullopt : strip->GetTabGroupForTab(opener);
    if (opener >= 0 && !group && ShellFlag(@"MerlinShell.groupLinkTabs") &&
        !strip->IsTabPinned(opener) && !strip->GetSplitForTab(opener)) {
      group = strip->AddToNewGroup({opener});
    }
    // Several pages opened at once stay behind the one in front.
    chrome::AddTabAt(browser, destination, opener >= 0 ? opener + 1 : -1,
        opener < 0 && !args->FindBool("background").value_or(false), group);
    return Ok();
  }
  if (name == shell::method::kPageFocus) {
    // Keys go back to the page after a panel, popover or the address field.
    if (auto* contents = strip->GetActiveWebContents(); contents && !contents->IsCrashed()) contents->Focus();
    return Ok();
  }
  if (name == shell::method::kModalCanStartControlT) {
    auto* controller = modal_browser::ModalBrowserController::From(browser);
    // A window without a controller reports Normal in its full snapshot.
    return Ok(base::Value(!controller || controller->CanStartControlT()));
  }
  if (name == shell::method::kModalCommand) {
    const auto* text = args->FindString("text");
    auto* c = modal_browser::ModalBrowserController::From(browser);
    if (!text || !c) return Error("Invalid modal command");
    const auto error = c->RunCommandLine(*text);
    return error.empty() ? Ok() : Error(error);
  }
  if (name == shell::method::kSpacesActivate) {
    // The space the window shows, and which of its spaces are kept on disk
    // under which name (shell/crates/merlin-state/src/spaces.rs).
    const auto* space = args->FindString("spaceId");
    const auto* saved = args->FindString("saved");
    const auto* others = args->FindDict("savedSpaces");
    auto* c = modal_browser::ModalBrowserController::From(browser);
    if (!space || !saved || !others || !c) return Error("Invalid space");
    if (!modal_browser::IsSpaceId(*space)) return Error("Invalid space");
    std::map<std::string, std::string> saved_spaces;
    for (const auto [saved_name, id] : *others) {
      if (id.is_string() && saved_spaces.size() < 1000) saved_spaces[saved_name] = id.GetString();
    }
    c->SetActiveSpace(*space, *saved, std::move(saved_spaces));
    return Ok();
  }
  if (name.starts_with("modal.palette.")) {
    auto* controller = modal_browser::ModalBrowserController::From(browser);
    if (!controller) return Error("Command service unavailable");
    const auto modal = controller->ShellModalState();
    const auto* palette = modal.FindDict("palette");
    if (!palette || !palette->FindBool("visible").value_or(false)) return Error("The command menu has closed");
    if (name == shell::method::kModalPaletteText) {
      const auto* text = args->FindString("text");
      if (!text) return Error("Missing command menu text");
      controller->OnPaletteTextChanged(base::UTF8ToUTF16(*text));
    } else if (name == shell::method::kModalPaletteSelect) {
      const auto index = args->FindInt("index");
      const auto revision = args->FindInt("revision");
      const auto* rows = palette->FindList("rows");
      if (!index || *index < 0 || !rows || static_cast<size_t>(*index) >= rows->size() ||
          !revision || state->revision() != *revision)
        return Error("The command results changed; choose the item again");
      controller->OnPaletteRowClicked(*index);
    } else if (name == shell::method::kModalPaletteKey) {
      const auto* key = args->FindString("key");
      if (!key) return Error("Missing command menu key");
      using Key = modal_browser::ffi::PaletteKey;
      if (*key == shell::palette_key::kAccept) controller->OnPaletteKey(Key::Accept);
      else if (*key == shell::palette_key::kCancel) controller->OnPaletteKey(Key::Cancel);
      else if (*key == shell::palette_key::kNext) controller->OnPaletteKey(Key::Next);
      else if (*key == shell::palette_key::kPrevious) controller->OnPaletteKey(Key::Previous);
      else return Error("Invalid command menu key");
    } else return Error("Unknown command menu action");
    return Ok();
  }
  if (name == shell::method::kDownloadsRetryWebKit) {
    const int at = FindTab(strip, args->FindString("tabId"));
    const auto* raw_url = args->FindString("url");
    const GURL url(raw_url ? *raw_url : std::string());
    if (at < 0 || !modal_browser::ShowsWebKit(strip->GetWebContentsAt(at)) ||
        !url.is_valid() || !url.SchemeIsHTTPOrHTTPS() || url.has_username() || url.has_password())
      return Error("This download cannot be retried");
    constexpr auto annotation = net::DefineNetworkTrafficAnnotation("merlin_webkit_download_retry", R"(
      semantics {
        sender: "Merlin WebKit download retry"
        description: "Fetches a file that a WebKit tab offered for download."
        trigger: "The user chooses Retry Download in Chromium from the site menu."
        data: "The file URL and any applicable credentials in Chromium's profile."
        destination: WEBSITE
      }
      policy {
        cookies_allowed: YES
        cookies_store: "user"
        setting: "This download only runs on explicit user request."
        policy_exception_justification: "Not implemented."
      })");
    auto* frame = strip->GetWebContentsAt(at)->GetPrimaryMainFrame();
    auto params = frame->CreateDownloadUrlParameters(url, annotation);
    params->set_has_user_gesture(true);
    browser->GetProfile()->GetDownloadManager()->DownloadUrl(std::move(params));
    return Ok();
  }
  if (name == shell::method::kDownloadsOpenFolder) {
    modal_browser::OpenMerlinDownloadsFolder(browser->GetProfile());
    return Ok();
  }
  if (name == shell::method::kDownloadsOpen || name == shell::method::kDownloadsCancel || name == shell::method::kDownloadsAct) {
    uint32_t id;
    const auto* value = args->FindString("downloadId");
    if (!value || !base::StringToUint(*value, &id)) return Error("Invalid download ID");
    std::string action = name == shell::method::kDownloadsOpen ? shell::download_action::kOpen
                                                                : shell::download_action::kCancel;
    if (name == shell::method::kDownloadsAct) {
      const auto* requested = args->FindString("action");
      const auto& actions = shell::download_action::kAll;
      if (!requested || std::find(actions.begin(), actions.end(), *requested) == actions.end())
        return Error("Invalid download action");
      action = *requested;
    }
    const auto error = modal_browser::RunMerlinDownloadAction(browser->GetProfile(), action, id);
    return error.empty() ? Ok() : Error(error);
  }
  if (name == shell::method::kAppearanceSet) {
    const auto* mode = args->FindString("mode");
    const auto* accent = args->FindString("accent");
    const auto reduced = args->FindBool("reduceMotion");
    const auto& modes = shell::appearance_mode::kAll;
    const auto& accents = shell::appearance_accent::kAll;
    if (!mode || std::find(modes.begin(), modes.end(), *mode) == modes.end() ||
        !accent || std::find(accents.begin(), accents.end(), *accent) == accents.end() || !reduced)
      return Error("Invalid appearance preference");
    browser->GetProfile()->GetPrefs()->SetDict("merlin.shell.appearance",
        Dict().Set("mode", *mode).Set("accent", *accent).Set("reduceMotion", *reduced));
    // Pages glide to what is found in them unless motion is reduced, which is
    // one of the browser's own settings for them (patch 0158).
    for (const auto& [_, peer] : GetRegistry().windows) {
      if (peer->browser()->GetProfile() != browser->GetProfile()) continue;
      for (auto* tab : *peer->browser()->GetTabStripModel()) {
        auto* contents = tab->GetContents();
        if (contents->GetOrCreateWebPreferences().smooth_scroll_for_find_enabled == *reduced)
          contents->NotifyPreferencesChanged();
      }
    }
    // Pages and native dialogs follow the same scheme as the shell.
    if (auto* theme = ThemeServiceFactory::GetForProfile(browser->GetProfile()))
      theme->SetBrowserColorScheme(*mode == shell::appearance_mode::kLight ? ThemeService::BrowserColorScheme::kLight
          : *mode == shell::appearance_mode::kDark ? ThemeService::BrowserColorScheme::kDark
          : ThemeService::BrowserColorScheme::kSystem);
    return Ok();
  }
  if (name == shell::method::kPermissionsAnswer || name == shell::method::kPromptsUpdate) {
    const auto* id = args->FindString("promptId");
    const auto* action = args->FindString("actionId");
    if (!id || (name == shell::method::kPermissionsAnswer && !action) || state->prompts.empty() ||
        *state->prompts.front().description.FindString("id") != *id)
      return Error("This prompt is no longer active");
    auto& pending = state->prompts.front();
    if (const auto* text = args->FindString("text")) {
      if (!pending.description.FindDict("input") || text->size() > 32 * 1024) return Error("Invalid prompt input");
      pending.draft.text = *text;
    }
    if (const auto suppress = args->FindBool("suppress")) {
      if (*suppress && !pending.description.FindBool("canSuppress").value_or(false)) return Error("Invalid prompt option");
      pending.draft.suppress = *suppress;
    }
    if (name == shell::method::kPromptsUpdate) return Ok();
    // A sign-in's password comes only with its answer.
    if (const auto* secret = args->FindString("secret")) {
      if (!pending.description.FindDict("secret") || secret->size() > 4096) return Error("Invalid prompt input");
      pending.draft.secret = *secret;
    }
    const auto* actions = pending.description.FindList("actions");
    bool allowed = false;
    if (actions) for (const auto& candidate : *actions) {
      const auto* candidate_id = candidate.GetDict().FindString("id");
      if (candidate_id && *candidate_id == *action) allowed = true;
    }
    if (!allowed) return Error("Invalid prompt action");
    if (base::TimeTicks::Now() - pending.shown < base::Milliseconds(500))
      return Error("Wait a moment before answering this prompt");
    auto callback = std::move(pending.reply);
    auto reply = std::move(pending.draft);
    reply.action = *action;
    state->prompts.pop_front();
    if (!state->prompts.empty()) state->prompts.front().shown = base::TimeTicks::Now();
    state->Changed();
    // The callback may close this browser. Do not touch state afterwards.
    if (callback) std::move(callback).Run(std::move(reply));
    return Ok();
  }
  const auto* tab_id = args->FindString("tabId");
  int index = FindTab(strip, tab_id);
  if (tab_id && state->SharesTabs()) {
    auto& registry = GetRegistry();
    auto& shared_order = registry.shared_orders[browser->GetProfile()];
    if (name == shell::method::kTabsMove && std::ranges::contains(shared_order, *tab_id)) {
      const auto* before = args->Find("beforeId");
      if (before && (before->is_none() || (before->is_string() &&
            std::ranges::contains(shared_order, before->GetString())))) {
        if (before->is_string() && *tab_id == before->GetString()) return Ok();
        std::erase(shared_order, *tab_id);
        const auto target = before->is_none() ? shared_order.end() :
            std::ranges::find(shared_order, before->GetString());
        shared_order.insert(target, *tab_id);
        state->Changed();
        // Also keep the native strip in order where it owns both tabs.
        if (index < 0 || (before->is_string() && FindTab(strip, &before->GetString()) < 0)) return Ok();
      }
    }
    if (index < 0) {
      for (const auto& [id, owner] : registry.windows) {
        if (owner.get() == state || !owner->SharesTabs() || owner->browser()->GetProfile() != browser->GetProfile())
          continue;
        auto* source = owner->browser()->GetTabStripModel();
        int match = FindTab(source, tab_id);
        if (!owner->IsSharedTab(match)) continue;
        if (name != shell::method::kTabsActivate)
          return Call(id.c_str(), method, json);
        if (source->count() == 1 || (source->GetTabGroupForTab(match) &&
              std::ranges::all_of(owner->browser()->GetAllTabInterfaces(), [&](auto* tab) { return tab->GetGroup() == source->GetTabGroupForTab(match); })))
          chrome::AddTabAt(owner->browser(), GURL("about:blank"), -1, false);
        match = FindTab(source, tab_id);
        if (match < 0) return Error("That tab closed while Merlin was moving it");
        if (const auto group = source->GetTabGroupForTab(match)) {
          auto detached = source->DetachTabGroupForInsertion(*group);
          strip->InsertDetachedTabGroupAt(std::move(detached), strip->count());
        } else {
          auto detached = source->DetachTabAtForInsertion(match);
          strip->InsertDetachedTabAt(strip->count(), std::move(detached), AddTabTypes::ADD_ACTIVE);
        }
        index = FindTab(strip, tab_id);
        break;
      }
    }
  }
  if (index < 0) return Error("Tab has closed or belongs to another window");
  auto* contents = strip->GetWebContentsAt(index);
  // Shared tab IDs resolve through the same profile and ownership checks as
  // the other tab methods above. Reading the icon never moves the tab.
  if (name == shell::method::kFaviconsGet) return Ok(FaviconData(contents));
  if (name == shell::method::kFindFocus) {
    const auto focused = args->FindBool("focused");
    if (!focused) return Error("Missing find focus state");
    const auto id = *args->FindString("tabId");
    if (*focused && index == strip->active_index()) state->find_focused_tab = id;
    else if (state->find_focused_tab == id) state->find_focused_tab.clear();
  } else if (name == shell::method::kFindQuery) {
    const auto* text = args->FindString("text");
    const auto forward = args->FindBool("forward");
    if (!text || !forward || index != strip->active_index()) return Error("Find is only available in the current tab");
    auto* controller = FindBarController::From(browser);
    auto value = base::UTF8ToUTF16(*text);
    controller->find_bar()->SetFindTextAndSelectedRange(value, gfx::Range(value.size()));
    controller->OnUserChangedFindText(value);
    find_in_page::FindTabHelper::FromWebContents(contents)->StartFinding(value, *forward, false, true);
  } else if (name == shell::method::kTabsKeepAwake) {
    auto awake = args->FindBool("awake");
    auto* unit = resource_coordinator::TabLifecycleUnitExternal::FromWebContents(contents);
    if (!unit || !awake) return Error("This tab's sleep setting is unavailable");
    unit->SetAutoDiscardable(!*awake);
    state->Changed();
  } else if (name == shell::method::kTabsSleep) {
    using performance_manager::policies::CanDiscardResult;
    using performance_manager::policies::DiscardEligibilityPolicy;
    constexpr auto reason = mojom::LifecycleUnitDiscardReason::PROACTIVE;
    auto* unit = resource_coordinator::TabLifecycleUnitExternal::FromWebContents(contents);
    if (!unit || !unit->IsAutoDiscardable() || index == strip->active_index() ||
        strip->IsTabPinned(index) || strip->GetSplitForTab(index) ||
        modal_browser::ShowsWebKit(contents) || contents->IsLoading() ||
        contents->GetCurrentlyPlayingVideoCount() || contents->IsCurrentlyAudible())
      return Error("This tab is in use or is being kept awake");
    const auto page = performance_manager::PerformanceManager::GetPrimaryPageNodeForWebContents(contents);
    auto* policy = DiscardEligibilityPolicy::GetFromGraph(performance_manager::PerformanceManager::GetGraph());
    // Use Memory Saver's form, media, capture and site protections. A direct
    // user request only waives the time since the tab was last visible.
    if (!page || !policy || policy->CanDiscard(page.get(), reason, /*ignore_recent_visibility=*/true)
            != CanDiscardResult::kEligible || !unit->DiscardTab(reason))
      return Error("This tab has protected content or unsaved changes");
    state->Changed();
  } else if (name == shell::method::kTabsBookmark) {
    // The page the tab shows (WebKit's, not Chromium's hidden one) goes into
    // the Bookmarks Bar folder, which the bar and the sidebar show; without
    // `bookmarked` the star toggles.
    const auto bookmarked = args->FindBool("bookmarked");
    if (!modal_browser::SetPageBookmarked(contents, bookmarked.value_or(!modal_browser::IsPageBookmarked(contents))))
      return Error("This page cannot be bookmarked");
  } else if (name == shell::method::kTabsMute) {
    const auto muted = args->FindBool("muted");
    if (!muted) return Error("Missing muted state");
    SetTabAudioMuted(contents, *muted, TabMutedReason::kAudioIndicator, std::string());
    state->Changed();
  } else if (name == shell::method::kTabsMedia) {
    // The sidebar's player: the same as the page's own controls, or the
    // keyboard's media keys, would do.
    const auto* action = args->FindString("action");
    auto* session = content::MediaSession::GetIfExists(contents);
    if (!action) return Error("Missing media action");
    if (!session) return Error("This tab has no media");
    using Suspend = content::MediaSession::SuspendType;
    if (*action == shell::media_action::kPlay) session->Resume(Suspend::kUI);
    else if (*action == shell::media_action::kPause) session->Suspend(Suspend::kUI);
    else if (*action == shell::media_action::kNext) session->NextTrack();
    else if (*action == shell::media_action::kPrevious) session->PreviousTrack();
    else return Error("Unknown media action");
    state->Changed();
  } else if (name == shell::method::kTabsSeek) {
    // The player's line was wound to another place.
    const auto seconds = args->FindDouble("seconds");
    auto* session = content::MediaSession::GetIfExists(contents);
    if (!seconds || !std::isfinite(*seconds) || *seconds < 0) return Error("Invalid place in the track");
    if (!session) return Error("This tab has no media");
    session->SeekTo(base::Seconds(*seconds));
  } else if (name == shell::method::kTabsEndCapture) {
    // The page lets go of the camera and the microphone, and keeps its right
    // to ask for them again. Its screen sharing isn't this button's.
    WindowState::CaptureIndicator()->StopMediaCapturing(contents, MediaStreamCaptureIndicator::kUserMedia);
  } else if (name == shell::method::kNavigationHistory) {
    // The back and forward lists, for the menu a held or right-clicked
    // Back or Forward button shows. At most 50 entries each way.
    auto& controller = contents->GetController();
    const int current = controller.GetCurrentEntryIndex();
    const int first = std::max(0, current - 50);
    const int last = std::min(controller.GetEntryCount() - 1, current + 50);
    List entries;
    for (int i = first; i <= last; ++i) {
      auto* entry = controller.GetEntryAtIndex(i);
      entries.Append(Dict().Set("index", i).Set("title", base::UTF16ToUTF8(entry->GetTitleForDisplay()))
          .Set("url", entry->GetVirtualURL().spec()));
    }
    return Ok(base::Value(Dict().Set("current", current).Set("entries", std::move(entries))));
  } else if (name == shell::method::kNavigationGo) {
    const auto at = args->FindInt("index");
    auto& controller = contents->GetController();
    if (!at || *at < 0 || *at >= controller.GetEntryCount()) return Error("That page is no longer in this tab's history");
    if (*at != controller.GetCurrentEntryIndex()) controller.GoToIndex(*at);
  } else if (name == shell::method::kTabsSetSpace) {
    const auto* space = args->FindString("space");
    if (!space || !modal_browser::SetTabSpace(contents, *space)) return Error("Invalid space");
    if (auto* c = modal_browser::ModalBrowserController::From(browser)) c->TabSpaceChanged();
    state->Changed();
  } else if (name == shell::method::kTabsSetEngineOverlay) {
    const auto* overlay = args->Find("overlay");
    if (!overlay || (!overlay->is_none() && !overlay->is_dict())) return Error("Invalid engine overlay");
    if (overlay->is_none()) {
      modal_browser::PageIdentity::Clear(contents);
    } else {
      const auto* engine = overlay->GetDict().FindString("engine");
      const auto* url = overlay->GetDict().FindString("url");
      const auto* title = overlay->GetDict().FindString("title");
      const GURL target(url ? *url : std::string());
      if (!engine || *engine != "webkit" || !title || !target.SchemeIsHTTPOrHTTPS() || title->size() > 64 * 1024)
        return Error("Invalid engine overlay");
      modal_browser::PageIdentity::Show(contents, target, base::UTF8ToUTF16(*title));
    }
    state->Changed();  // A restored WebKit page, now claimed, leaves the snapshot.
  } else if (name == shell::method::kTabsActivate) strip->ActivateTabAt(index);
  else if (name == shell::method::kTabsClose) {
    if (!modal_browser::ClosePinnedShellTab(browser, index))
      strip->CloseWebContentsAt(index, TabCloseTypes::CLOSE_USER_GESTURE | TabCloseTypes::CLOSE_CREATE_HISTORICAL_TAB);
  }
  else if (name == shell::method::kTabsPin) {
    auto pinned = args->FindBool("pinned");
    if (!pinned) return Error("Missing pinned state");
    strip->SetTabPinned(index, *pinned);
  } else if (name == shell::method::kTabsGroup) {
    // {groupId: string} joins that group; {groupId: null, title?} starts one.
    const auto* key = args->Find("groupId");
    if (!key || (!key->is_none() && !key->is_string())) return Error("Invalid group");
    std::optional<tab_groups::TabGroupId> group;
    if (key->is_string()) {
      group = modal_browser::FindGroup(strip, key->GetString());
      if (!group) return Error("That group has closed");
    }
    const auto* title = args->FindString("title");
    const std::string error = modal_browser::GroupTab(strip, index, group, title ? *title : std::string());
    if (!error.empty()) return Error(error.c_str());
  } else if (name == shell::method::kTabsUngroup) {
    const std::string error = modal_browser::UngroupTab(strip, index);
    if (!error.empty()) return Error(error.c_str());
  } else if (name == shell::method::kTabsMove) {
    const auto* before = args->Find("beforeId");
    if (!before || (!before->is_none() && !before->is_string())) return Error("Invalid tab destination");
    int target = before->is_none() ? strip->count() - 1 : FindTab(strip, &before->GetString());
    if (target < 0) return Error("Destination tab has closed");
    // A tab in a split view moves with the other side, as the tabs show them as one.
    if (const auto split = strip->GetSplitForTab(index)) {
      MoveSplit(strip, *split, before->is_none() ? -1 : target);
      return Ok();
    }
    if (!before->is_none() && target > index) --target;
    strip->MoveWebContentsAt(index, target, false);
  } else if (name == shell::method::kNavigationBack) {
    if (contents->GetController().CanGoBack()) contents->GetController().GoBack();
  } else if (name == shell::method::kNavigationForward) {
    if (contents->GetController().CanGoForward()) contents->GetController().GoForward();
  } else if (name == shell::method::kNavigationReload) contents->GetController().Reload(content::ReloadType::NORMAL, true);
  else if (name == shell::method::kNavigationStop) contents->Stop();
  else if (name == shell::method::kNavigationOpen) {
    auto* text = args->FindString("text");
    if (!text) return Error("Missing navigation text");
    GURL url = ResolveAddress(browser->GetProfile(), *text);
    if (!url.is_valid()) return Error("This address cannot be opened");
    contents->GetController().LoadURL(url, content::Referrer(), ui::PAGE_TRANSITION_TYPED, std::string());
  } else if (name == shell::method::kTabsSplit) {
    // A tab dropped on the page: it shows beside the tab it was dropped on
    // (`beside`, else the active tab), on the side it was dropped on, and
    // takes the focus. One command, so the page never shows the other tab
    // alone on the way.
    const auto* side = args->FindString("side");
    const auto& sides = shell::split_side::kAll;
    if (!side || std::find(sides.begin(), sides.end(), *side) == sides.end())
      return Error("Invalid split side");
    if (browser->GetType() != BrowserWindowInterface::TYPE_NORMAL) return Error("This window can't show a split view");
    if (const auto* beside = args->FindString("beside")) {
      const int at = FindTab(strip, beside);
      if (at < 0) return Error("That tab has closed");
      if (at == index) return Error("Choose another tab to show beside this one");
      if (at != strip->active_index()) strip->ActivateTabAt(at);
    }
    const int active = strip->active_index();
    if (active < 0 || index == active) return Error("Choose another tab to show beside this one");
    tabs::TabInterface* dropped = strip->GetTabAtIndex(index);
    // Splits hold two tabs: the dropped one replaces the other side.
    if (const auto current = strip->GetSplitForTab(active)) strip->RemoveSplit(*current);
    if (const auto other = strip->GetSplitForTab(strip->GetIndexOfTab(dropped))) strip->RemoveSplit(*other);
    const bool stacked = *side == shell::split_side::kTop || *side == shell::split_side::kBottom;
    const auto id = strip->AddToNewSplit({strip->GetIndexOfTab(dropped)},
        split_tabs::SplitTabVisualData(stacked ? split_tabs::SplitTabLayout::kStacked : split_tabs::SplitTabLayout::kSideBySide),
        split_tabs::SplitTabCreatedSource::kDragAndDropTab);
    const auto members = strip->GetSplitData(id)->ListTabs();
    const bool first = *side == shell::split_side::kLeft || *side == shell::split_side::kTop;
    if (!members.empty() && (members.front() == dropped) != first) strip->ReverseTabsInSplit(id);
    strip->ActivateTabAt(strip->GetIndexOfTab(dropped));
  } else if (name == shell::method::kTabsUnsplit) {
    // Both tabs stay open, side by side in the tabs, and the page shows this one alone.
    const auto split = strip->GetSplitForTab(index);
    if (!split) return Error("This tab isn't in a split view");
    strip->RemoveSplit(*split);
  } else if (name == shell::method::kTabsSetSplitRatio) {
    // The divider was moved: the share of the first of the two. It is kept
    // with the split, across restarts too.
    const auto ratio = args->FindDouble("ratio");
    const auto split = strip->GetSplitForTab(index);
    if (!ratio || !(*ratio >= 0.1 && *ratio <= 0.9)) return Error("Invalid split");
    if (!split) return Error("This tab isn't in a split view");
    strip->UpdateSplitRatio(*split, *ratio);
  } else if (name == shell::method::kTabsDetach) {
    // A tab dragged out of the window becomes a window of its own, the size
    // of this one, with its tabs under the pointer.
    if (browser->GetType() != BrowserWindowInterface::TYPE_NORMAL) return Error("This tab can't move to a new window");
    if (const auto split = strip->GetSplitForTab(index)) strip->RemoveSplit(*split);
    tabs::TabInterface* moving = strip->GetTabAtIndex(index);
    const int at = strip->GetIndexOfTab(moving);
    if (!chrome::CanMoveTabsToNewWindow(browser, {at})) return Error("This is the window's only tab");
    const gfx::Rect old_bounds = browser->GetWindow()->GetRestoredBounds();
    const gfx::Point cursor = display::Screen::Get()->GetCursorScreenPoint();
    chrome::MoveTabsToNewWindow(browser, {at});
    if (auto* target = moving->GetBrowserWindowInterface(); target && target != browser && target->GetWindow()) {
      constexpr int kGrabX = 96, kGrabY = 18;
      target->GetWindow()->SetBounds(gfx::Rect(cursor.x() - kGrabX, cursor.y() - kGrabY,
                                               old_bounds.width(), old_bounds.height()));
    }
  } else return Error("Unsupported engine method");
  return Ok();
}
uint64_t Subscribe(MerlinEventCallback callback, void* context) {
  if (!callback || !Enabled() || !content::BrowserThread::CurrentlyOn(content::BrowserThread::UI)) return 0;
  auto& registry = GetRegistry();
  const auto id = ++registry.next_listener;
  registry.listeners.emplace(id, Listener{callback, context});
  return id;
}
void Unsubscribe(uint64_t id) {
  if (content::BrowserThread::CurrentlyOn(content::BrowserThread::UI)) GetRegistry().listeners.erase(id);
}
// MERLIN_TRACE_FILE=<file> appends "page-shown <tab> <ms since the Unix
// epoch>" whenever a page's view goes into the window, so benchmarks can time
// a tab switch to the page actually on screen.
void TracePageShown(const std::string& tab) {
  static FILE* file = [] {
    const char* path = getenv("MERLIN_TRACE_FILE");
    return path && path[0] ? fopen(path, "a") : nullptr;
  }();
  if (!file) return;
  fprintf(file, "page-shown %s %.1f\n", tab.c_str(), base::Time::Now().InMillisecondsFSinceUnixEpoch());
  fflush(file);
}
// Chromium gives a page a new RenderWidgetHostViewCocoa on most navigations
// and removes the old one a moment later. The page view's layer has no view
// delegate to veto implicit actions inside the shell, so each sublayer change
// cross-faded the whole page over a quarter second. Pages appear at once.
void DisableImplicitAnimations(NSView* page) {
  CALayer* layer = page.layer;
  if (!layer || layer.actions[@"sublayers"] == NSNull.null) return;
  NSMutableDictionary* actions = [layer.actions mutableCopy] ?: [NSMutableDictionary dictionary];
  for (NSString* key in @[ @"sublayers", @"onOrderIn", @"onOrderOut", @"transition", @"contents", @"hidden", @"opacity",
                           @"bounds", @"position" ])
    actions[key] = NSNull.null;
  layer.actions = actions;
}
// Puts the page at `index` into `container`. As BrowserView restores focus to
// the page on a tab switch: modal keys and page shortcuts need the page to
// hold focus. A text field (the address, the command menu, a panel's field)
// keeps it.
NSView* PlacePage(TabStripModel* strip, int index, NSView* container) {
  TRACE_EVENT("browser", "Merlin.Pages.Place");
  NSView* page = strip->GetWebContentsAt(index)->GetNativeView().GetNativeNSView();
  if (page.window && page.window != container.window) return nil;
  if (page.superview != container) [container addSubview:page];
  DisableImplicitAnimations(page);
  page.frame = container.bounds;
  // Chromium creates a background tab's view hidden and relies on Views'
  // NativeViewHost to unhide it (WebContentsViewMac::CreateView). Without
  // this, a tab opened in the background stays blank once shown.
  page.hidden = NO;
  NSResponder* responder = container.window.firstResponder;
  if (index == strip->active_index() && ![responder isKindOfClass:NSText.class] &&
      ![responder isKindOfClass:NSTextField.class])
    strip->GetWebContentsAt(index)->Focus();
  TracePageShown(TabId(strip->GetTabAtIndex(index)));
  return page;
}
void* AttachPage(const char* window, const char* tab, void* parent) {
  if (!Enabled() || !parent || !content::BrowserThread::CurrentlyOn(content::BrowserThread::UI)) return nullptr;
  auto* state = FindWindow(window);
  if (!state || !tab) return nullptr;
  auto* owner = state->browser()->GetWindow();
  NSView* container = (__bridge NSView*)parent;
  if (!owner || !container.window || container.window != owner->GetNativeWindow().GetNativeNSWindow()) return nullptr;
  if (tab == kPageHolder) {
    state->page_container = container;
    return parent;
  }
  if (tab == kExtensionPopupView) {
    auto* contents = modal_browser::ShellExtensionPopupContents(state->browser());
    NSView* popup = contents ? contents->GetNativeView().GetNativeNSView() : nil;
    if (!popup || (popup.window && popup.window != container.window)) return nullptr;
    [container addSubview:popup];
    DisableImplicitAnimations(popup);
    popup.frame = container.bounds;
    popup.hidden = NO;  // As in PlacePage.
    contents->WasShown();
    contents->Focus();
    return (__bridge void*)popup;
  }
  if (tab == kPeekView) {
    auto* contents = modal_browser::MerlinPeekContents(state->browser());
    NSView* peek = contents ? contents->GetNativeView().GetNativeNSView() : nil;
    if (!peek || (peek.window && peek.window != container.window)) return nullptr;
    for (NSView* view in [container.subviews copy])
      if (view != peek) [view removeFromSuperview];
    if (peek.superview != container) [container addSubview:peek];
    DisableImplicitAnimations(peek);
    peek.frame = container.bounds;
    peek.hidden = NO;  // As in PlacePage.
    // The shell insets the page inside its card (PeekOverlay.tsx): rounded to
    // the card's radius less the inset (radius.dialog - space.sm), so the
    // corners are concentric. PromoteMerlinPeek squares them again.
    peek.wantsLayer = YES;
    peek.layer.cornerRadius = 10;
    peek.layer.cornerCurve = kCACornerCurveContinuous;
    peek.layer.masksToBounds = YES;
    contents->WasShown();
    NSResponder* responder = container.window.firstResponder;
    if (![responder isKindOfClass:NSText.class] && ![responder isKindOfClass:NSTextField.class]) contents->Focus();
    return (__bridge void*)peek;
  }
  auto* strip = state->browser()->GetTabStripModel();
  const std::string id(tab);
  const int index = FindTab(strip, &id);
  const int active = strip->active_index();
  const auto split = active >= 0 ? strip->GetSplitForTab(active) : std::nullopt;
  if (index < 0 || (index != active && (!split || strip->GetSplitForTab(index) != split))) return nullptr;
  NSView* page = PlacePage(strip, index, container);
  if (!page) return nullptr;
  // A page shown alone: its view is where the next tab switch shows the
  // next page, before React has re-rendered.
  if (index == active && !split) state->page_container = container;
  return (__bridge void*)page;
}
void DetachPage(const char* window, const char* tab, void* parent) {
  if (!Enabled() || !parent || !tab || !content::BrowserThread::CurrentlyOn(content::BrowserThread::UI)) return;
  auto* state = FindWindow(window);
  if (!state) return;
  if (tab == kExtensionPopupView) {
    auto* contents = modal_browser::ShellExtensionPopupContents(state->browser());
    NSView* popup = contents ? contents->GetNativeView().GetNativeNSView() : nil;
    if (popup.superview == (__bridge NSView*)parent) [popup removeFromSuperview];
    return;
  }
  if (tab == kPeekView) {
    // The card's page may be a tab's that is no longer in front.
    for (NSView* view in [((__bridge NSView*)parent).subviews copy]) [view removeFromSuperview];
    return;
  }
  const std::string id(tab);
  auto* strip = state->browser()->GetTabStripModel();
  int index = FindTab(strip, &id);
  if (index < 0) return;
  NSView* page = strip->GetWebContentsAt(index)->GetNativeView().GetNativeNSView();
  if (page.superview == (__bridge NSView*)parent) [page removeFromSuperview];
}
}  // namespace

namespace modal_browser {
void MerlinAutoPipWindowSightChanged(BrowserWindowInterface* browser,
                                      bool visible) {
  if (auto* state = FindWindow(WindowId(browser).c_str())) {
    state->auto_pip.WindowSightChanged(visible);
    if (visible && std::exchange(state->peer_refresh_pending, false))
      state->ScheduleSnapshot();
  }
}

void MerlinAutoPipWillHide(BrowserWindowInterface* browser,
                           content::WebContents* contents) {
  if (auto* state = FindWindow(WindowId(browser).c_str())) {
    state->auto_pip.WillHide(contents);
  }
}

void RevealActivePage(BrowserWindowInterface* browser, bool start_page) {
  TRACE_EVENT("browser", "Merlin.Pages.Reveal");
  if (!Enabled() || !browser) return;
  auto* state = FindWindow(WindowId(browser).c_str());
  NSView* container = state ? state->page_container : nil;
  auto* strip = browser->GetTabStripModel();
  const int active = strip->active_index();
  // Split views and the start page are laid out by React; so is a window
  // whose page view React has not placed yet.
  if (!container || !container.window || active < 0 || start_page || strip->GetSplitForTab(active)) return;
  NSView* next = strip->GetWebContentsAt(active)->GetNativeView().GetNativeNSView();
  for (NSView* view in [container.subviews copy])
    if (view != next) [view removeFromSuperview];
  PlacePage(strip, active, container);
}
}  // namespace modal_browser

namespace {
void ReleaseString(char* json) { free(json); }
const MerlinEngineAPI kAPI = {1, sizeof(MerlinEngineAPI), Call, ReleaseString, Subscribe, Unsubscribe, AttachPage, DetachPage};
}  // namespace

// Synchronous lookup for WebKit popup policy, using Chromium's public suffix list.
extern "C" __attribute__((visibility("default"))) bool MerlinSameSite(const char* opener, const char* target) {
  const GURL first(opener), second(target);
  return first.is_valid() && second.is_valid() && first.SchemeIsHTTPOrHTTPS() && second.SchemeIsHTTPOrHTTPS() &&
      net::registry_controlled_domains::SameDomainOrHost(first, second, net::registry_controlled_domains::INCLUDE_PRIVATE_REGISTRIES);
}

extern "C" __attribute__((visibility("default"))) const MerlinEngineAPI* MerlinEngineGetAPI(uint32_t version) {
  return version == 1 ? &kAPI : nullptr;
}

namespace {
// A bridge reply ({"ok", "value"} or {"ok": false, "error"}), as a shell call's answer.
void AnswerShellCall(modal_browser::ShellCallDone done, const Dict& reply) {
  if (reply.FindBool("ok").value_or(false)) {
    const base::Value* value = reply.Find("value");
    std::move(done).Run(true, value ? base::WriteJson(*value).value_or("null") : "null");
    return;
  }
  const auto* error = reply.FindString("error");
  std::move(done).Run(false, error && !error->empty() ? *error : "The engine call failed");
}
}  // namespace

namespace {
// test.shell, which only shell-call reaches (never React): a window's
// interface state, or a failure made on purpose to see it recover.
void RunShellTest(BrowserWindowInterface* browser, const Dict& args, modal_browser::ShellCallDone done) {
  auto* state = FindWindow(WindowId(browser).c_str());
  const auto* action = args.FindString("action");
  namespace test = shell::test_shell_action;
  if (!action) {
    std::move(done).Run(false, "test.shell needs an action");
  } else if (*action == test::kState) {
    // This window's, and every window's by ID.
    Dict windows;
    for (const auto& [id, window] : GetRegistry().windows) {
      // With the window's space data, whether it's on screen (one of each
      // Merlin window's is: merlin_space_windows.h) and its tabs' addresses.
      auto* b = window->browser();
      List urls;
      for (int i = 0; i < b->GetTabStripModel()->count(); ++i)
        urls.Append(b->GetTabStripModel()->GetWebContentsAt(i)->GetVisibleURL().spec());
      windows.Set(id, Dict().Set("ready", window->shell_ready).Set("failures", window->shell_failures)
          .Set("data", b->GetProfile()->IsOffTheRecord() ? std::string() : modal_browser::SpaceDataId(b->GetProfile()))
          .Set("visible", b->GetWindow()->IsVisible()).Set("urls", std::move(urls)));
    }
    Dict value = Dict().Set("ready", state->shell_ready).Set("failures", state->shell_failures)
        .Set("lastError", state->shell_last_error).Set("windows", std::move(windows));
    std::move(done).Run(true, base::WriteJson(value).value_or("null"));
  } else if (*action == test::kThrowInRender || *action == test::kThrowInTimer) {
    // The interface throws while drawing (its error boundary catches it), or
    // from a timer, outside React (the host reloads the bridge).
    GetRegistry().Emit(Dict().Set("type", "test.throw").Set("windowId", WindowId(browser))
        .Set("where", *action == test::kThrowInRender ? "render" : "timer"));
    std::move(done).Run(true, "null");
  } else if (*action == test::kReloadBridge) {
    if (!modal_browser::ReloadReactShell("test.shell reloadBridge")) {
      std::move(done).Run(false, "This host can't reload its interface");
      return;
    }
    std::move(done).Run(true, "null");
  } else if (*action == test::kOpenCompactField) {
    // As its shortcut would from any app, without pressing keys for real.
    GetRegistry().Emit(Dict().Set("type", "test.compactField").Set("windowId", std::string()));
    std::move(done).Run(true, "null");
  } else {
    std::move(done).Run(false, "Unknown test.shell action");
  }
}
}  // namespace

namespace modal_browser {
void RunShellCallForTesting(BrowserWindowInterface* browser, const std::string& method,
                            const std::string& args_json, ShellCallDone done) {
  if (!Enabled() || !browser || !FindWindow(WindowId(browser).c_str())) {
    std::move(done).Run(false, "This window has no React shell");
    return;
  }
  auto args = base::JSONReader::ReadDict(args_json, base::JSON_PARSE_RFC);
  if (!args) {
    std::move(done).Run(false, "Expected an argument object");
    return;
  }
  const std::string window = WindowId(browser);
  if (method == shell::method::kTestShell) {
    RunShellTest(browser, *args, std::move(done));
    return;
  }
  const auto& requests = shell::method::kRequests;
  const bool request = std::find(requests.begin(), requests.end(), method) != requests.end();
  auto& registry = GetRegistry();
  Registry::ReplyKey key;
  if (request) {
    // As EngineClient.request does: a fresh ID, answered by a "reply" event.
    if (args->Find("requestId")) {
      std::move(done).Run(false, "shell-call adds the request ID itself");
      return;
    }
    static uint64_t next_request = 0;
    key = {window, "browserctl-" + base::NumberToString(++next_request)};
    args->Set("requestId", key.second);
    registry.reply_waiters.emplace(key, base::BindOnce(&AnswerShellCall, std::move(done)));
    // A request that never answers (a folder picker nobody dismisses) fails.
    content::GetUIThreadTaskRunner({})->PostDelayedTask(FROM_HERE, base::BindOnce([](Registry::ReplyKey key) {
      GetRegistry().FinishReplyWaiter(key, Dict().Set("ok", false).Set("error", "The request did not answer within 30 seconds"));
    }, key), base::Seconds(30));
  }
  // The same entry point, argument checks and replies as React's calls.
  char* raw = Call(window.c_str(), method.c_str(), base::WriteJson(*args).value_or("{}").c_str());
  auto reply = base::JSONReader::ReadDict(raw ? raw : "", base::JSON_PARSE_RFC);
  ReleaseString(raw);
  if (!reply) reply = Dict().Set("ok", false).Set("error", "The engine's reply was not JSON");
  if (!request) {
    AnswerShellCall(std::move(done), *reply);
  } else if (!reply->FindBool("ok").value_or(false)) {
    // Refused before it started: no reply event will follow.
    registry.FinishReplyWaiter(key, *reply);
  }
}
bool ReactShellEnabled() { return Enabled(); }
bool IsShellStartUrl(const GURL& url) {
  if (url.is_empty() || url == url::kAboutBlankURL) return true;
  if (!url.SchemeIs("chrome")) return false;
  const std::string_view host = url.host();
  return (url.path() == "/" || url.path().empty()) &&
         (host == "newtab" || host == "new-tab-page" || host == "merlin-start");
}
bool ShowsShellStartPage(BrowserWindowInterface* browser, content::WebContents* contents) {
  auto* state = Enabled() && browser ? FindWindow(WindowId(browser).c_str()) : nullptr;
  return state ? state->ShowsStartPage(contents) : IsShellStartUrl(contents->GetVisibleURL());
}
void ShellPageScrolled(BrowserWindowInterface* browser) {
  if (!Enabled() || !browser) return;
  if (auto* state = FindWindow(WindowId(browser).c_str())) state->PageScrolled();
}
void NotifyShellWindow(BrowserWindowInterface* browser) {
  if (!Enabled() || !browser) return;
  if (auto* state = FindWindow(WindowId(browser).c_str())) state->ActiveChanged();
}
void NotifyShellTab(BrowserWindowInterface* browser, tabs::TabInterface* tab) {
  if (!Enabled() || !browser) return;
  if (auto* state = FindWindow(WindowId(browser).c_str())) state->TabChanged(tab);
}
void NotifyShellModal(BrowserWindowInterface* browser) {
  if (!Enabled() || !browser) return;
  if (auto* state = FindWindow(WindowId(browser).c_str())) state->ScheduleSnapshot();
}
void SetShellFindState(BrowserWindowInterface* browser, Dict find) {
  if (!Enabled() || !browser) return;
  if (auto* state = FindWindow(WindowId(browser).c_str())) { state->find = std::move(find); state->ScheduleSnapshot(); }
}
int SetShellAccess(BrowserWindowInterface* browser, base::Value access) {
  auto* state = Enabled() && browser ? FindWindow(WindowId(browser).c_str()) : nullptr;
  if (!state) return 0;
  // The number never starts again, so the shell can tell a second time from
  // the first one being repeated in another snapshot.
  if (access.is_dict()) access.GetDict().Set("times", ++state->access_times);
  else if (state->access.is_none()) return state->access_times;
  state->access = std::move(access);
  state->ScheduleSnapshot();
  return state->access_times;
}
bool ShellSaidAccess(BrowserWindowInterface* browser, int times) {
  auto* state = FindWindow(WindowId(browser).c_str());
  return state && times > 0 && state->access_said >= times;
}
bool ShellFindHasFocus(BrowserWindowInterface* browser) {
  auto* state = FindWindow(WindowId(browser).c_str());
  auto* strip = browser->GetTabStripModel();
  return state && strip->active_index() >= 0 &&
      state->find_focused_tab == TabId(strip->GetTabAtIndex(strip->active_index()));
}
void SendShellEvent(BrowserWindowInterface* browser, const char* type) {
  if (!Enabled() || !browser) return;
  GetRegistry().Emit(Dict().Set("type", type).Set("windowId", WindowId(browser)));
}
bool ShowShellLinkAddress(BrowserWindowInterface* browser, content::WebContents* source, const GURL& url) {
  if (!Enabled() || !browser) return false;
  auto* strip = browser->GetTabStripModel();
  const int index = strip->GetIndexOfWebContents(source);
  if (index < 0) return true;
  // One line is shown, and a page can make an address of any length (data:).
  constexpr size_t kMost = 1024;
  std::string text;
  if (const std::string& spec = url.possibly_invalid_spec(); spec.size() > 8 * kMost) {
    text = spec.substr(0, kMost);
  } else {
    base::TruncateUTF8ToByteSize(FormatShellDisplayUrl(url).url, kMost, &text);
  }
  GetRegistry().Emit(Dict().Set("type", "page.link").Set("windowId", WindowId(browser))
      .Set("tabId", TabId(strip->GetTabAtIndex(index))).Set("text", std::move(text)));
  return true;
}
bool ShellHistorySwipe(gfx::NativeView view, bool forward, double progress, bool ready, bool ended) {
  NSView* page = view.GetNativeNSView();
  if (!Enabled() || !page.window) return false;
  for (const auto& [id, state] : GetRegistry().windows) {
    auto* window = state->browser()->GetWindow();
    if (!window || window->GetNativeWindow().GetNativeNSWindow() != page.window) continue;
    GetRegistry().Emit(Dict().Set("type", "history.swipe").Set("windowId", id)
        .Set("direction", forward ? "forward" : "back").Set("progress", std::isfinite(progress) ? progress : 0.0)
        .Set("ready", ready).Set("ended", ended));
    return true;
  }
  return false;
}
bool HandleShellModifiedLink(BrowserWindowInterface* browser,
                             content::WebContents* source, const GURL& url,
                             bool background) {
  if (!Enabled() || !url.SchemeIsHTTPOrHTTPS() ||
      browser->GetType() != BrowserWindowInterface::TYPE_NORMAL)
    return false;
  auto* state = FindWindow(WindowId(browser).c_str());
  auto* strip = browser->GetTabStripModel();
  if (!state || strip->GetActiveWebContents() != source ||
      state->last_link_click.is_null() || base::TimeTicks::Now() - state->last_link_click > base::Seconds(1))
    return false;
  constexpr int keys = blink::WebInputEvent::kShiftKey | blink::WebInputEvent::kAltKey |
      blink::WebInputEvent::kMetaKey | blink::WebInputEvent::kControlKey;
  const int pressed = state->last_link_modifiers & keys;
  NSString* peek = [NSUserDefaults.standardUserDefaults stringForKey:@"MerlinShell.peekModifier"];
  if ((pressed == blink::WebInputEvent::kShiftKey && [peek isEqualToString:@"shift"]) ||
      (pressed == blink::WebInputEvent::kAltKey && [peek isEqualToString:@"option"])) {
    state->last_link_click = base::TimeTicks();
    return OpenMerlinPeek(browser, url);
  }
  const int at = strip->active_index();
  if (background && pressed == blink::WebInputEvent::kMetaKey &&
      ShellFlag(@"MerlinShell.groupLinkTabs") && at >= 0 && !strip->IsTabPinned(at) &&
      !strip->GetSplitForTab(at) && !strip->GetTabGroupForTab(at)) {
    strip->AddToNewGroup({at});
    state->last_link_click = base::TimeTicks();
  }
  return false;
}
bool PeekShellOptionDownload(BrowserWindowInterface* browser,
                             content::WebContents* source, const GURL& url) {
  if (!Enabled() || !browser) return false;
  auto* state = FindWindow(WindowId(browser).c_str());
  // Blink waits for the double-click interval before dispatching an
  // Option-click download. Use the same gesture lifetime as link navigation.
  if (!state || !(state->last_link_modifiers & blink::WebInputEvent::kAltKey))
    return false;
  return HandleShellModifiedLink(browser, source, url, false);
}
bool ReopenTabWithUndo(BrowserWindowInterface* browser) {
  return Enabled() && browser && browser->GetType() == BrowserWindowInterface::TYPE_NORMAL &&
      ShellFlag(@"MerlinShell.undoReopensTab");
}
void KeepSharedTabsOnWindowClose(BrowserWindowInterface* browser) {
  if (!Enabled() || browser_shutdown::IsTryingToQuit()) return;
  auto* state = FindWindow(WindowId(browser).c_str());
  if (!state || !state->SharesTabs()) return;
  auto* source = browser->GetTabStripModel();
  if (source->empty()) return;
  TabStripModel* target = nullptr;
  for (const auto& [_, peer] : GetRegistry().windows) {
    if (peer.get() != state && peer->SharesTabs() &&
        peer->browser()->GetProfile() == browser->GetProfile() &&
        !peer->browser()->GetTabStripModel()->closing_all() &&
        !peer->browser()->GetTabStripModel()->empty()) {
      target = peer->browser()->GetTabStripModel();
      break;
    }
  }
  if (!target) return;
  std::vector<std::string> candidates;
  for (auto* tab : *source) {
    if (WindowState::CanShare(tab)) candidates.push_back(TabId(tab));
  }
  for (const auto& id : candidates) {
    const int index = FindTab(source, &id);
    if (index < 0) continue;
    const auto group = source->GetTabGroupForTab(index);
    if (group) {
      bool all_shared = true;
      int members = 0;
      for (auto* tab : *source) {
        if (tab->GetGroup() != group) continue;
        all_shared &= WindowState::CanShare(tab);
        ++members;
      }
      if (all_shared) {
        if (members == source->count()) chrome::AddTabAt(browser, GURL("about:blank"), -1, false);
        target->InsertDetachedTabGroupAt(source->DetachTabGroupForInsertion(*group), target->count());
        continue;
      }
    }
    // Leaving one local tab avoids a recursive window close during transfer.
    if (source->count() == 1) chrome::AddTabAt(browser, GURL("about:blank"), -1, false);
    const int current = FindTab(source, &id);
    if (current >= 0)
      target->InsertDetachedTabAt(target->count(), source->DetachTabAtForInsertion(current), 0);
  }
}

bool IsIdleShellStartTab(content::WebContents* contents) {
  return base::FeatureList::IsEnabled(kMerlinNativeStartIdle) && Enabled() &&
         IsUncommittedStart(contents) && !contents->GetController().GetPendingEntry();
}

bool AddShellStartTab(BrowserWindowInterface* browser, bool launch) {
  if (!Enabled() || !browser || browser->GetType() != BrowserWindowInterface::TYPE_NORMAL ||
      browser->GetProfile()->GetPrefs()->GetString(prefs::kNewTabPageLocationOverride) != "about:blank")
    return false;
  const std::string id = WindowId(browser);
  if (!FindWindow(id.c_str())) return false;
  const bool warm = launch && base::FeatureList::IsEnabled(kMerlinWarmLaunchSpare) &&
                    browser->GetProfile()->IsRegularProfile() &&
                    !browser->GetProfile()->IsOffTheRecord();

  // The shell paints and handles input on this surface. Keep a real tab and
  // the initial empty document, so first navigation replaces it and no
  // renderer or back entry is needed for the start page itself. Never use
  // this path for URLs (including explicit about:blank) or web popups.
  content::WebContents::CreateParams params(browser->GetProfile());
  params.desired_renderer_state = content::WebContents::CreateParams::kNoRendererProcess;
  auto contents = content::WebContents::Create(params);
  contents->GetController().GetLastCommittedEntry()->SetVirtualURL(GURL("about:blank"));
  auto start = contents->GetWeakPtr();
  auto* strip = browser->GetTabStripModel();
  strip->AddWebContents(std::move(contents), TabStripModel::kNoTab, ui::PAGE_TRANSITION_TYPED,
                        AddTabTypes::ADD_ACTIVE, strip->GetFocusedGroup());
  // There's no navigation commit for SessionTabHelper to observe.
  if (start) {
    auto& controller = start->GetController();
    if (auto* entry = controller.GetLastCommittedEntry(); entry && entry->IsInitialEntry())
      controller.NotifyEntryChanged(entry);
    if (warm && start) {
      if (auto* state = FindWindow(id.c_str()); state && !state->onboarding) {
        state->launch_start = start;
        state->MaybeWarmLaunch();
      }
    }
  }
  return true;
}

bool OpenNewTabPopup(BrowserWindowInterface* browser) {
  if (!Enabled() || !browser || browser->GetType() != BrowserWindowInterface::TYPE_NORMAL ||
      browser->GetTabStripModel()->empty() || !FindWindow(WindowId(browser).c_str()))
    return false;
  // The shell keeps this setting in AppKit's defaults (shell/crates/merlin-macos/src/defaults.rs).
  NSString* value = [NSUserDefaults.standardUserDefaults stringForKey:@"MerlinShell.newTabPopup"];
  if (![value isEqualToString:@"on"]) return false;
  GetRegistry().Emit(Dict().Set("type", "panel.open").Set("windowId", WindowId(browser)).Set("panel", "newTab"));
  return true;
}
bool ClosePinnedShellTab(BrowserWindowInterface* browser, int index) {
  if (!Enabled() || browser->GetType() != BrowserWindowInterface::TYPE_NORMAL)
    return false;
  auto* strip = browser->GetTabStripModel();
  if (!strip->ContainsIndex(index) || !strip->IsTabPinned(index)) return false;

  const auto handle = strip->GetTabAtIndex(index)->GetHandle();
  if (const auto split = strip->GetSplitForTab(index)) strip->RemoveSplit(*split);
  if (strip->active_index() == index) {
    // Select another live page first so Chromium will reload the pin only
    // when it is selected again. A window with only sleeping pins gets a start page.
    int next = TabStripModel::kNoTab;
    for (int offset = 1; offset < strip->count(); ++offset) {
      const int candidate = (index + offset) % strip->count();
      if (!strip->GetWebContentsAt(candidate)->WasDiscarded()) {
        next = candidate;
        break;
      }
    }
    if (next == TabStripModel::kNoTab) chrome::AddTabAt(browser, GURL("about:blank"), -1, true);
    else strip->ActivateTabAt(next);
  }
  // The discard keeps the pin, ID and history. It can destroy the source
  // WebContents, so wait until any keyboard event from that page has returned.
  content::GetUIThreadTaskRunner({})->PostTask(FROM_HERE, base::BindOnce(
      [](base::WeakPtr<BrowserWindowInterface> window, tabs::TabHandle target) {
        auto* tab = target.Get();
        if (!window || !tab || tab->GetBrowserWindowInterface() != window.get() ||
            !tab->IsPinned() || tab->IsVisible()) return;
        auto* unit = resource_coordinator::TabLifecycleUnitExternal::FromWebContents(tab->GetContents());
        if (unit && unit->GetTabState() != mojom::LifecycleUnitState::DISCARDED)
          unit->DiscardTab(mojom::LifecycleUnitDiscardReason::EXTERNAL);
      }, browser->GetWeakPtr(), handle));
  return true;
}
bool CycleShellTabs(BrowserWindowInterface* browser, bool forward) {
  auto* state = Enabled() && browser ? FindWindow(WindowId(browser).c_str()) : nullptr;
  if (!state || !state->switcher) return false;
  state->switcher->Cycle(forward);
  return true;
}
bool SendShellSpaceEvent(BrowserWindowInterface* browser, std::string_view verb, std::string_view arg,
                         std::string_view space) {
  if (!Enabled() || !browser || !FindWindow(WindowId(browser).c_str())) return false;
  GetRegistry().Emit(Dict().Set("type", "space.command").Set("windowId", WindowId(browser))
      .Set("verb", verb).Set("arg", arg).Set("spaceId", space));
  return true;
}
void SendShellLinkRouted(BrowserWindowInterface* browser, Dict note) {
  if (!Enabled() || !browser || !FindWindow(WindowId(browser).c_str())) return;
  // The window may only just have been made: its interface hears it once drawn.
  WhenReactWindowDrawn(browser, base::BindOnce([](std::string window, Dict note) {
    GetRegistry().Emit(Dict().Set("type", "link.routed").Set("windowId", window).Set("note", std::move(note)));
  }, WindowId(browser), std::move(note)));
}
bool OpenShellPanel(BrowserWindowInterface* browser, const char* panel) {
  if (!Enabled() || !browser || !FindWindow(WindowId(browser).c_str())) return false;
  GetRegistry().Emit(Dict().Set("type", "panel.open").Set("windowId", WindowId(browser)).Set("panel", panel));
  return true;
}
std::string ShowShellPrompt(BrowserWindowInterface* browser, Dict prompt,
                            base::OnceCallback<void(ShellPromptReply)> reply) {
  auto* state = browser && Enabled() ? FindWindow(WindowId(browser).c_str()) : nullptr;
  if (!state) {
    if (reply) std::move(reply).Run(ShellPromptReply());
    return {};
  }
  const auto id = base::Uuid::GenerateRandomV4().AsLowercaseString();
  prompt.Set("id", id);
  // Where the shell shows it: beside the address ("site"), over the page
  // ("page") or centred in the window.
  if (const auto* anchor = prompt.FindString("anchor"); !anchor || (*anchor != "site" && *anchor != "page"))
    prompt.Set("anchor", "window");
  auto position = state->prompts.end();
  if (!prompt.FindBool("quiet").value_or(false)) {
    position = std::find_if(state->prompts.begin(), state->prompts.end(), [](const auto& pending) {
      return pending.description.FindBool("quiet").value_or(false);
    });
  }
  ShellPromptReply draft;
  if (const auto* input = prompt.FindDict("input"))
    if (const auto* value = input->FindString("defaultValue")) draft.text = *value;
  state->prompts.insert(position, ShellPrompt{std::move(prompt), std::move(reply), std::move(draft), base::TimeTicks::Now()});
  state->Changed();
  return id;
}
std::string ShellPromptInput(BrowserWindowInterface* browser, const std::string& id) {
  auto* state = browser && Enabled() ? FindWindow(WindowId(browser).c_str()) : nullptr;
  if (state) for (const auto& prompt : state->prompts)
    if (*prompt.description.FindString("id") == id) return prompt.draft.text;
  return {};
}
void CancelShellPrompt(BrowserWindowInterface* browser, const std::string& id) {
  auto* state = browser && Enabled() ? FindWindow(WindowId(browser).c_str()) : nullptr;
  if (!state) return;
  const auto it = std::find_if(state->prompts.begin(), state->prompts.end(), [&id](const auto& prompt) {
    return *prompt.description.FindString("id") == id;
  });
  if (it == state->prompts.end()) return;
  // Caller is tearing down the request; do not call its callback again.
  state->prompts.erase(it);
  if (!state->prompts.empty()) state->prompts.front().shown = base::TimeTicks::Now();
  state->Changed();
}
void ShowShellSessionCrashedPrompt(BrowserWindowInterface* browser) {
  if (!browser || browser->GetProfile()->IsOffTheRecord()) return;
  // As Chromium's bubble does: until this is answered, the last session stays
  // marked as crashed, so it can still be restored.
  std::unique_ptr<ExitTypeService::CrashedLock> lock;
  if (auto* exit_type = ExitTypeService::GetInstanceForProfile(browser->GetProfile()))
    lock = exit_type->CreateCrashedLock();
  ShowShellPrompt(browser, Dict().Set("kind", "confirm").Set("origin", "Merlin")
      .Set("title", "Restore your tabs?")
      .Set("message", "Merlin quit unexpectedly. The windows and tabs you had open can open again.")
      .Set("actions", List()
          .Append(Dict().Set("id", "dismiss").Set("label", "Not now").Set("emphasis", "normal"))
          .Append(Dict().Set("id", "restore").Set("label", "Restore tabs").Set("emphasis", "primary"))),
      // A window can finish closing before its queued reply runs.
      base::BindOnce([](base::WeakPtr<BrowserWindowInterface> browser, std::unique_ptr<ExitTypeService::CrashedLock>,
                        ShellPromptReply reply) {
        if (reply.action != "restore" || !browser || browser_shutdown::HasShutdownStarted() || browser->IsDeleteScheduled())
          return;
        SessionRestore::RestoreSessionAfterCrash(browser.get());
      }, browser->GetWeakPtr(), std::move(lock)));
}
}  // namespace modal_browser
