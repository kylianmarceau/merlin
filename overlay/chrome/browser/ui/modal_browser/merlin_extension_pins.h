// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EXTENSION_PINS_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EXTENSION_PINS_H_

#include <string>

#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/scoped_observation.h"
#include "base/values.h"
#include "chrome/browser/ui/toolbar/toolbar_actions_model.h"

class Profile;
namespace content {
class WebContents;
}

namespace modal_browser {

// The extensions kept in the toolbar, in Chromium's own list, so they are
// the profile's, keep their order and go when an extension does. Browser UI
// thread only.
class ExtensionPins : public ToolbarActionsModel::Observer {
 public:
  // `changed` runs when a pinned extension, its badge or its icon changes.
  ExtensionPins(Profile* profile, base::RepeatingClosure changed);
  ExtensionPins(const ExtensionPins&) = delete;
  ExtensionPins& operator=(const ExtensionPins&) = delete;
  ~ExtensionPins() override;

  // The snapshot's `extensions`, as they are on `page`'s tab: [{id, name,
  // title, icon, badge, badgeColor, active}]. `icon` names the picture that
  // LoadExtensionIcon gives.
  base::ListValue State(content::WebContents* page) const;

  // ToolbarActionsModel::Observer:
  void OnToolbarActionAdded(const ToolbarActionsModel::ActionId&) override;
  void OnToolbarActionRemoved(const ToolbarActionsModel::ActionId&) override;
  void OnToolbarActionUpdated(const ToolbarActionsModel::ActionId&) override;
  void OnToolbarModelInitialized() override;
  void OnToolbarPinnedActionsChanged() override;
  void OnToolbarActionsModelShutdown() override;

 private:
  const raw_ptr<Profile> profile_;
  base::RepeatingClosure changed_;
  base::ScopedObservation<ToolbarActionsModel, ToolbarActionsModel::Observer>
      model_{this};
};

// Adds `pinned`, and the `icon` LoadExtensionIcon gives, to an entry of
// MerlinExtensionList.
void DescribeExtensionPin(Profile* profile,
                          content::WebContents* page,
                          base::DictValue& entry);

// Return an error to show, or empty.
std::string PinExtension(Profile* profile, const std::string& id, bool pinned);
std::string MovePinnedExtension(Profile* profile,
                                const std::string& id,
                                int index);

// The extension's picture on `page`'s tab, 2x: {key, url}, or none. `done`
// may run before this returns.
void LoadExtensionIcon(Profile* profile,
                       content::WebContents* page,
                       const std::string& id,
                       base::OnceCallback<void(base::Value)> done);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EXTENSION_PINS_H_
