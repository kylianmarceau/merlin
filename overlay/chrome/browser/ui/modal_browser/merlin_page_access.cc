// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_page_access.h"

#include <string>
#include <utility>

#include "base/functional/bind.h"
#include "base/strings/utf_string_conversions.h"
#include "base/time/time.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/exclusive_access/exclusive_access_manager.h"
#include "chrome/browser/ui/exclusive_access/fullscreen_controller.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_vocabulary.h"
#include "chrome/browser/ui/url_identity.h"
#include "chrome/browser/ui/views/exclusive_access/exclusive_access_bubble_views.h"
#include "content/public/browser/web_contents.h"
#include "url/gurl.h"
#include "url/origin.h"
#include "url/url_constants.h"

namespace modal_browser {
namespace {

// The shell waits for the Mac to have given the window the screen, which takes
// it about a second, and for its words to have come down.
constexpr base::TimeDelta kUnsaid = base::Seconds(3);

bool TakesScreen(ExclusiveAccessBubbleType type) {
  return type == EXCLUSIVE_ACCESS_BUBBLE_TYPE_FULLSCREEN_EXIT_INSTRUCTION ||
         type == EXCLUSIVE_ACCESS_BUBBLE_TYPE_FULLSCREEN_POINTERLOCK_EXIT_INSTRUCTION ||
         type == EXCLUSIVE_ACCESS_BUBBLE_TYPE_KEYBOARD_LOCK_EXIT_INSTRUCTION;
}

const char* Kind(ExclusiveAccessBubbleType type) {
  namespace kind = shell::access_kind;
  switch (type) {
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_FULLSCREEN_POINTERLOCK_EXIT_INSTRUCTION:
      return kind::kFullscreenPointer;
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_POINTERLOCK_EXIT_INSTRUCTION:
      return kind::kPointer;
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_KEYBOARD_LOCK_EXIT_INSTRUCTION:
      return kind::kKeyboard;
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_EXTENSION_FULLSCREEN_EXIT_INSTRUCTION:
      return kind::kExtension;
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_FULLSCREEN_EXIT_INSTRUCTION:
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_BROWSER_FULLSCREEN_EXIT_INSTRUCTION:
    case EXCLUSIVE_ACCESS_BUBBLE_TYPE_NONE:
      return kind::kFullscreen;
  }
}

// The page's site as Chromium's bubble writes it: the address, or the name of
// the extension or app it belongs to. A file on the Mac has none.
std::string Site(Profile* profile, const url::Origin& origin) {
  if (origin.opaque() || origin.scheme() == url::kFileScheme) return std::string();
  using Type = UrlIdentity::Type;
  return base::UTF16ToUTF8(
      UrlIdentity::CreateFromUrl(profile, origin.GetURL(),
                                 {Type::kDefault, Type::kFile, Type::kIsolatedWebApp, Type::kChromeExtension},
                                 {.default_options = {UrlIdentity::DefaultFormatOptions::kOmitCryptographicScheme}})
          .name);
}

}  // namespace

// static
bool PageAccess::Says(ExclusiveAccessBubbleType type) {
  return type != EXCLUSIVE_ACCESS_BUBBLE_TYPE_NONE &&
         type != EXCLUSIVE_ACCESS_BUBBLE_TYPE_BROWSER_FULLSCREEN_EXIT_INSTRUCTION;
}

PageAccess::PageAccess(BrowserWindowInterface* browser,
                       ExclusiveAccessBubbleViewsContext* context,
                       const ExclusiveAccessBubbleParams& params,
                       ExclusiveAccessBubbleHideCallback hidden)
    : ExclusiveAccessBubble(params), browser_(browser), context_(context), hidden_(std::move(hidden)) {
  Begin(TakesScreen(params.type));
}

PageAccess::~PageAccess() {
  Answer(ExclusiveAccessBubbleHideReason::kInterrupted);
  SetShellAccess(browser_, base::Value());
}

void PageAccess::Update(const ExclusiveAccessBubbleParams& params, ExclusiveAccessBubbleHideCallback hidden) {
  // A download adds to what the page has, which stays as it was.
  const bool changed = params.has_download != params_.has_download ||
                       (!params.has_download && (params.type != params_.type || params.origin != params_.origin));
  if (!changed && !params.force_update && showing()) return;
  const bool takes_screen = !params.has_download && !TakesScreen(params_.type) && TakesScreen(params.type);
  params_.has_download = params.has_download;
  if (!params.has_download) {
    params_.type = params.type;
    params_.origin = params.origin;
  }
  if (chromium_) {
    chromium_->Update(params, std::move(hidden));
    return;
  }
  Answer(ExclusiveAccessBubbleHideReason::kInterrupted);
  hidden_ = std::move(hidden);
  Begin(takes_screen);
}

void PageAccess::GivenBack() {
  params_.type = EXCLUSIVE_ACCESS_BUBBLE_TYPE_NONE;
  shown_ = false;
  unsaid_.Stop();
  SetShellAccess(browser_, base::Value());
  if (chromium_) chromium_->HideImmediately();
  Answer(ExclusiveAccessBubbleHideReason::kInterrupted);
}

void PageAccess::OnInput() {
  if (!taken()) return;
  if (chromium_) chromium_->OnUserInput();
  else OnUserInput();
}

bool PageAccess::showing() const {
  return chromium_ ? chromium_->IsShowing() || chromium_->IsVisible() : shown_;
}

void PageAccess::Show() {
  shown_ = true;
  times_ = SetShellAccess(browser_, Described());
  if (times_) unsaid_.Start(FROM_HERE, kUnsaid, this, &PageAccess::SayOtherwise);
  else SayOtherwise();
}

void PageAccess::Hide() {
  shown_ = false;
  // Only what was on screen can have been read.
  if (ShellSaidAccess(browser_, times_)) Answer(ExclusiveAccessBubbleHideReason::kTimeout);
}

void PageAccess::Begin(bool takes_screen) {
  ShowAndStartTimers();
  // A page that took the screen without having been touched says so again at
  // the first touch: nobody may have been looking.
  auto* page = ExclusiveAccessManager::From(browser_)->fullscreen_controller()->exclusive_access_tab();
  if (takes_screen && page && !page->HasRecentInteraction()) SetMustShowOnNextInteraction();
}

void PageAccess::SayOtherwise() {
  if (chromium_ || !taken() || ShellSaidAccess(browser_, times_)) return;
  // The shell may only have been slow. Then it isn't to say it as well.
  SetShellAccess(browser_, base::Value());
  chromium_ = std::make_unique<ExclusiveAccessBubbleViews>(context_, params_, std::move(hidden_));
}

void PageAccess::Answer(ExclusiveAccessBubbleHideReason reason) {
  if (hidden_) std::move(hidden_).Run(reason);
}

base::Value PageAccess::Described() const {
  const bool extension = params_.type == EXCLUSIVE_ACCESS_BUBBLE_TYPE_EXTENSION_FULLSCREEN_EXIT_INSTRUCTION;
  return base::Value(base::DictValue()
                         .Set("kind", Kind(params_.type))
                         .Set("site", extension ? std::string() : Site(browser_->GetProfile(), params_.origin))
                         .Set("download", params_.has_download));
}

}  // namespace modal_browser
