// Copyright 2026 The Merlin Authors. BSD-style license; see LICENSE.
#include "chrome/browser/ui/modal_browser/merlin_react_permission_prompt.h"
#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/bind_post_task.h"
#include "base/task/sequenced_task_runner.h"
#include "chrome/browser/permissions/system/system_permission_settings.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/modal_browser/merlin_shell_bridge.h"
#include "chrome/browser/ui/tabs/tab_strip_model.h"
#include "components/permissions/embedded_permission_prompt_flow_model.h"
#include "components/permissions/permission_request.h"
#include "components/permissions/permission_util.h"
#include "components/permissions/request_type.h"
#include "content/public/browser/web_contents.h"
#include "url/origin.h"

namespace modal_browser {
namespace {
using Variant = permissions::EmbeddedPermissionPromptFlowModel::Variant;

class ReactPermissionPrompt final : public permissions::PermissionPrompt {
 public:
  ReactPermissionPrompt(BrowserWindowInterface* browser,
                        content::WebContents* contents,
                        Delegate* delegate)
      : browser_(browser->GetWeakPtr()),
        contents_(contents->GetWeakPtr()),
        delegate_(delegate->GetWeakPtr()) {
    base::ListValue actions;
    auto action = [](const char* id, const char* label, const char* emphasis) {
      return base::DictValue()
          .Set("id", id)
          .Set("label", label)
          .Set("emphasis", emphasis);
    };
    std::string title = "Site permission";
    bool temporary = !delegate->Requests().empty();
    std::string message;
    for (const auto& request : delegate->Requests()) {
      if (!message.empty())
        message += "\n";
      message += base::UTF16ToUTF8(request->GetMessageTextFragment());
      const auto setting = permissions::RequestTypeToContentSettingsType(
          request->request_type());
      temporary &=
          setting &&
          permissions::PermissionUtil::DoesSupportTemporaryGrants(*setting);
    }
    auto* flow = delegate->GetEmbeddedPromptFlowModel();
    if (flow) {
      variant_ = flow->prompt_variant();
    }
    // The same embedded request survives its site decision while macOS
    // permission is pending. Only a site-decision screen may grant it.
    switch (variant_) {
      case Variant::kAsk:
        actions.Append(action("dismiss", "Not now", "normal"));
        actions.Append(action("deny", "Block", "normal"));
        if (temporary)
          actions.Append(action("once", "Allow this time", "primary"));
        actions.Append(action("allow",
                              temporary ? "Allow on every visit" : "Allow",
                              temporary ? "normal" : "primary"));
        break;
      case Variant::kPreviouslyDenied:
        title = "Previously blocked for this site";
        actions.Append(action("dismiss", "Keep blocking", "normal"));
        if (temporary)
          actions.Append(action("once", "Allow this time", "primary"));
        break;
      case Variant::kPreviouslyGranted:
        title = "Already allowed for this site";
        actions.Append(action("deny", "Stop allowing", "normal"));
        actions.Append(action("dismiss", "Keep allowing", "primary"));
        break;
      case Variant::kOsPrompt:
        title = "Waiting for macOS permission";
        actions.Append(action("dismiss", "Cancel", "normal"));
        // Wait until the manager owns this view before advancing its flow.
        base::SequencedTaskRunner::GetCurrentDefault()->PostTask(
            FROM_HERE,
            base::BindOnce(&ReactPermissionPrompt::RequestSystemPermissions,
                           weak_factory_.GetWeakPtr()));
        break;
      case Variant::kOsSystemSettings:
        title = "Access is blocked in macOS";
        actions.Append(action("dismiss", "Close", "normal"));
        actions.Append(action("settings", "Open System Settings", "primary"));
        break;
      case Variant::kAdministratorGranted:
      case Variant::kAdministratorDenied:
        title = variant_ == Variant::kAdministratorGranted
                    ? "Allowed by your administrator"
                    : "Blocked by your administrator";
        actions.Append(action("dismiss", "OK", "primary"));
        break;
      case Variant::kUninitialized:
        actions.Append(action("dismiss", "Close", "normal"));
        break;
    }
    if ((variant_ == Variant::kAsk || variant_ == Variant::kPreviouslyDenied) &&
        delegate->Requests().size() == 1) {
      // Desktop defaults to legacy geolocation. If accuracy options are
      // enabled, describe the accuracy that the Allow buttons will grant.
      if (auto type = delegate->GetGeolocationPromptType()) {
        using GeoType = permissions::GeolocationPromptType;
        auto accuracy = type == GeoType::kApproximateOrPrecise
                            ? delegate->GetInitialGeolocationAccuracySelection()
                        : type == GeoType::kApproximateOnly
                            ? GeolocationAccuracy::kApproximate
                            : GeolocationAccuracy::kPrecise;
        grant_options_ =
            GeolocationPromptOptions{.selected_accuracy = accuracy};
        message += accuracy == GeolocationAccuracy::kPrecise
                       ? " (precise location)"
                       : " (approximate location)";
      }
    }
    const auto requesting =
        url::Origin::Create(delegate->GetRequestingOrigin());
    const auto embedding = url::Origin::Create(delegate->GetEmbeddingOrigin());
    if (requesting != embedding)
      message += "\nEmbedded by " + embedding.Serialize();
    quiet_ = delegate->ShouldCurrentRequestUseQuietUI();
    id_ = ShowShellPrompt(
        browser,
        base::DictValue()
            .Set("kind", "permission")
            .Set("anchor", "site")
            .Set("origin", requesting.Serialize())
            .Set("title", title)
            .Set("message", message)
            .Set("quiet", quiet_)
            .Set("actions", std::move(actions)),
        base::BindPostTaskToCurrentDefault(base::BindOnce(
            &ReactPermissionPrompt::Answer, weak_factory_.GetWeakPtr())));
    delegate->SetPromptShown();
  }
  ~ReactPermissionPrompt() override {
    weak_factory_.InvalidateWeakPtrs();
    if (browser_)
      CancelShellPrompt(browser_.get(), id_);
  }
  bool UpdateAnchor() override { return !!browser_; }
  TabSwitchingBehavior GetTabSwitchingBehavior() override {
    return delegate_ && delegate_->GetEmbeddedPromptFlowModel()
               ? kDestroyPromptAndIgnoreRequest
               : kDestroyPromptButKeepRequestPending;
  }
  permissions::PermissionPromptDisposition GetPromptDisposition()
      const override {
    return permissions::PermissionPromptDisposition::CUSTOM_MODAL_DIALOG;
  }
  bool IsAskPrompt() const override { return variant_ == Variant::kAsk; }
  std::optional<gfx::Rect> GetViewBoundsInScreen() const override {
    return std::nullopt;
  }
  std::vector<permissions::ElementAnchoredBubbleVariant> GetPromptVariants()
      const override {
    return {};
  }
  std::optional<permissions::feature_params::PermissionElementPromptPosition>
  GetPromptPosition() const override {
    return std::nullopt;
  }

 private:
  bool IsActive() const {
    return browser_ && contents_ &&
           browser_->GetTabStripModel()->GetActiveWebContents() ==
               contents_.get();
  }

  void RequestSystemPermissions() {
    if (!delegate_ || !IsActive())
      return;
    for (const auto& request : delegate_->Requests()) {
      auto type = request->GetContentSettingsType();
      if (system_permission_settings::CanPrompt(type)) {
        system_permission_settings::Request(
            type, base::BindPostTaskToCurrentDefault(base::BindOnce(
                      &ReactPermissionPrompt::SystemPermissionChanged,
                      weak_factory_.GetWeakPtr())));
      }
    }
    // Settings might already have changed before this task ran.
    SystemPermissionChanged();
  }

  void SystemPermissionChanged() {
    if (!delegate_ || !IsActive())
      return;
    for (const auto& request : delegate_->Requests()) {
      if (system_permission_settings::CanPrompt(
              request->GetContentSettingsType()))
        return;
    }
    delegate_->AdvanceOrFinalizeEmbeddedPromptFlow();
  }

  void Answer(ShellPromptReply reply) {
    auto action = std::move(reply.action);
    if (!delegate_)
      return;
    // A response can never grant a background or closed tab's request.
    if (!IsActive())
      action.clear();
    auto delegate = delegate_;
    delegate->SetDecisionTime();
    if (action == "settings") {
      for (const auto& request : delegate->Requests()) {
        auto type = request->GetContentSettingsType();
        if (system_permission_settings::IsDenied(type)) {
          system_permission_settings::OpenSystemSettings(contents_.get(), type);
          break;
        }
      }
    }
    // PermissionRequestManager may delete this prompt during any of these
    // calls.
    const auto options = grant_options_;
    if (action == "allow")
      delegate->Accept(options);
    else if (action == "once")
      delegate->AcceptThisTime(options);
    else if (action == "deny")
      delegate->Deny(std::monostate());
    else
      delegate->Dismiss(std::monostate());
  }
  base::WeakPtr<BrowserWindowInterface> browser_;
  base::WeakPtr<content::WebContents> contents_;
  base::WeakPtr<Delegate> delegate_;
  std::string id_;
  bool quiet_ = false;
  Variant variant_ = Variant::kAsk;
  PromptOptions grant_options_ = std::monostate();
  base::WeakPtrFactory<ReactPermissionPrompt> weak_factory_{this};
};
}  // namespace
std::unique_ptr<permissions::PermissionPrompt> CreateReactPermissionPrompt(
    BrowserWindowInterface* browser,
    content::WebContents* contents,
    permissions::PermissionPrompt::Delegate* delegate) {
  return std::make_unique<ReactPermissionPrompt>(browser, contents, delegate);
}
}  // namespace modal_browser
