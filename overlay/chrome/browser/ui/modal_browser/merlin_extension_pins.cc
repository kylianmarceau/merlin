// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_extension_pins.h"

#include <algorithm>
#include <utility>

#include "base/base64.h"
#include "base/functional/bind.h"
#include "base/strings/string_number_conversions.h"
#include "base/strings/stringprintf.h"
#include "chrome/browser/extensions/extension_tab_util.h"
#include "chrome/browser/profiles/profile.h"
#include "extensions/browser/extension_action.h"
#include "extensions/browser/extension_action_manager.h"
#include "extensions/browser/extension_registry.h"
#include "extensions/browser/image_loader.h"
#include "extensions/common/extension.h"
#include "extensions/common/icons/extension_icon_set.h"
#include "extensions/common/manifest_handlers/icons_handler.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/codec/png_codec.h"
#include "ui/gfx/geometry/size.h"
#include "ui/gfx/image/image.h"
#include "ui/gfx/image/image_skia.h"
#include "ui/gfx/image/image_skia_rep.h"

namespace modal_browser {

namespace {

// 18 points, drawn at 2x.
constexpr int kIconPixels = 36;

int TabIdOf(content::WebContents* page) {
  return page ? extensions::ExtensionTabUtil::GetTabId(page) : -1;
}

const extensions::Extension* Enabled(Profile* profile, const std::string& id) {
  auto* registry = extensions::ExtensionRegistry::Get(profile);
  return registry ? registry->enabled_extensions().GetByID(id) : nullptr;
}

extensions::ExtensionAction* ActionOf(Profile* profile,
                                      const extensions::Extension* extension) {
  auto* actions = extensions::ExtensionActionManager::Get(profile);
  return extension && actions ? actions->GetExtensionAction(*extension)
                              : nullptr;
}

SkBitmap Bitmap2x(const gfx::Image& image) {
  if (image.IsEmpty()) {
    return SkBitmap();
  }
  const gfx::ImageSkia skia = image.AsImageSkia();
  const gfx::ImageSkiaRep& rep = skia.GetRepresentation(2.0f);
  return rep.is_null() ? SkBitmap() : rep.GetBitmap();
}

// Changes whenever the picture does: the one the extension drew for the
// tab, or the one in its package.
std::string IconKey(const extensions::Extension& extension,
                    const extensions::ExtensionAction* action,
                    int tab) {
  if (action) {
    if (const gfx::Image set = action->GetExplicitlySetIcon(tab);
        !set.IsEmpty()) {
      return extension.id() + ":" +
             base::NumberToString(Bitmap2x(set).getGenerationID());
    }
  }
  return extension.id() + "@" + extension.VersionString();
}

base::Value Picture(std::string key, const SkBitmap& bitmap) {
  if (bitmap.drawsNothing()) {
    return base::Value();
  }
  const auto png =
      gfx::PNGCodec::EncodeBGRASkBitmap(bitmap, /*discard_transparency=*/false);
  if (!png) {
    return base::Value();
  }
  return base::Value(
      base::DictValue()
          .Set("key", std::move(key))
          .Set("url", "data:image/png;base64," + base::Base64Encode(*png)));
}

}  // namespace

ExtensionPins::ExtensionPins(Profile* profile, base::RepeatingClosure changed)
    : profile_(profile), changed_(std::move(changed)) {
  if (auto* model = ToolbarActionsModel::Get(profile)) {
    model_.Observe(model);
  }
}
ExtensionPins::~ExtensionPins() = default;

base::ListValue ExtensionPins::State(content::WebContents* page) const {
  base::ListValue pins;
  if (!model_.IsObserving() || !model_.GetSource()->actions_initialized()) {
    return pins;
  }
  const int tab = TabIdOf(page);
  for (const auto& id : model_.GetSource()->pinned_action_ids()) {
    const auto* extension = Enabled(profile_, id);
    const auto* action = ActionOf(profile_, extension);
    if (!action) {
      continue;
    }
    base::DictValue pin;
    pin.Set("id", id);
    pin.Set("name", extension->name());
    pin.Set("title", tab >= 0 ? action->GetTitle(tab) : std::string());
    pin.Set("icon", IconKey(*extension, action, tab));
    pin.Set("active", tab >= 0 && action->GetIsVisible(tab));
    if (tab >= 0) {
      if (std::string badge = action->GetDisplayBadgeText(tab);
          !badge.empty()) {
        const SkColor color = action->GetBadgeBackgroundColor(tab);
        pin.Set("badge", std::move(badge));
        // Chromium's own default is a blue; without a colour the shell uses
        // its accent.
        if (SkColorGetA(color) != 0) {
          pin.Set("badgeColor",
                  base::StringPrintf("#%02x%02x%02x", SkColorGetR(color),
                                     SkColorGetG(color), SkColorGetB(color)));
        }
      }
    }
    pins.Append(std::move(pin));
  }
  return pins;
}

void ExtensionPins::OnToolbarActionAdded(const ToolbarActionsModel::ActionId&) {
  changed_.Run();
}
void ExtensionPins::OnToolbarActionRemoved(
    const ToolbarActionsModel::ActionId&) {
  changed_.Run();
}
void ExtensionPins::OnToolbarActionUpdated(
    const ToolbarActionsModel::ActionId& id) {
  // Extensions out of the toolbar change their badges too.
  if (model_.GetSource()->IsActionPinned(id)) {
    changed_.Run();
  }
}
void ExtensionPins::OnToolbarModelInitialized() {
  changed_.Run();
}
void ExtensionPins::OnToolbarPinnedActionsChanged() {
  changed_.Run();
}
void ExtensionPins::OnToolbarActionsModelShutdown() {
  model_.Reset();
}

void DescribeExtensionPin(Profile* profile,
                          content::WebContents* page,
                          base::DictValue& entry) {
  const std::string* id = entry.FindString("id");
  auto* registry = extensions::ExtensionRegistry::Get(profile);
  const auto* extension = id && registry ? registry->GetInstalledExtension(*id)
                                         : nullptr;
  if (!extension) {
    return;
  }
  auto* model = ToolbarActionsModel::Get(profile);
  const auto* action = ActionOf(profile, Enabled(profile, *id));
  entry.Set("pinned", model && model->IsActionPinned(*id));
  entry.Set("icon", IconKey(*extension, action, TabIdOf(page)));
}

std::string PinExtension(Profile* profile, const std::string& id, bool pinned) {
  auto* model = ToolbarActionsModel::Get(profile);
  if (!model || !model->HasAction(id)) {
    return "This extension has no button to pin";
  }
  if (!pinned && model->IsActionForcePinned(id)) {
    return "Your organization keeps this extension in the toolbar";
  }
  if (model->IsActionPinned(id) != pinned) {
    model->SetActionVisibility(id, pinned);
  }
  return {};
}

std::string MovePinnedExtension(Profile* profile,
                                const std::string& id,
                                int index) {
  auto* model = ToolbarActionsModel::Get(profile);
  if (!model || !model->IsActionPinned(id)) {
    return "This extension isn’t in the toolbar";
  }
  const int last = static_cast<int>(model->pinned_action_ids().size()) - 1;
  model->MovePinnedAction(id, std::clamp(index, 0, last));
  return {};
}

void LoadExtensionIcon(Profile* profile,
                       content::WebContents* page,
                       const std::string& id,
                       base::OnceCallback<void(base::Value)> done) {
  auto* registry = extensions::ExtensionRegistry::Get(profile);
  const auto* extension = registry ? registry->GetInstalledExtension(id)
                                   : nullptr;
  if (!extension) {
    std::move(done).Run(base::Value());
    return;
  }
  const int tab = TabIdOf(page);
  const auto* action = ActionOf(profile, Enabled(profile, id));
  std::string key = IconKey(*extension, action, tab);
  if (action) {
    if (const gfx::Image set = action->GetExplicitlySetIcon(tab);
        !set.IsEmpty()) {
      std::move(done).Run(Picture(std::move(key), Bitmap2x(set)));
      return;
    }
  }
  // The toolbar's own picture first, then the extension's.
  extensions::ExtensionResource resource;
  if (action && action->default_icon()) {
    const std::string path = action->default_icon()->Get(
        kIconPixels, ExtensionIconSet::Match::kBigger);
    const std::string largest =
        path.empty() ? action->default_icon()->Get(
                           kIconPixels,
                           ExtensionIconSet::Match::kSmaller)
                     : path;
    if (!largest.empty()) {
      resource = extension->GetResource(largest);
    }
  }
  if (resource.empty()) {
    resource = extensions::IconsInfo::GetIconResource(
        extension, kIconPixels, ExtensionIconSet::Match::kBigger);
  }
  if (resource.empty()) {
    resource = extensions::IconsInfo::GetIconResource(
        extension, kIconPixels, ExtensionIconSet::Match::kSmaller);
  }
  if (resource.empty()) {
    std::move(done).Run(base::Value());
    return;
  }
  extensions::ImageLoader::Get(profile)->LoadImageAsync(
      extension, resource, gfx::Size(kIconPixels, kIconPixels),
      base::BindOnce(
          [](std::string key, base::OnceCallback<void(base::Value)> done,
             const gfx::Image& image) {
            std::move(done).Run(image.IsEmpty()
                                    ? base::Value()
                                    : Picture(std::move(key), image.AsBitmap()));
          },
          std::move(key), std::move(done)));
}

}  // namespace modal_browser
