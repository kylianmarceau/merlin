#include "chrome/browser/merlin_adblock/document_host.h"

#include <utility>

#include "base/feature_list.h"
#include "base/functional/bind.h"
#include "base/memory/self_deleting.h"
#include "base/memory/weak_ptr.h"
#include "chrome/browser/merlin_adblock/context.h"
#include "chrome/browser/merlin_adblock/service.h"
#include "components/merlin_adblock/common/features.h"
#include "content/public/browser/document_service.h"
#include "content/public/browser/document_user_data.h"
#include "content/public/browser/navigation_handle_user_data.h"
#include "content/public/browser/render_frame_host.h"

namespace merlin_adblock {
namespace {
// Only browser decisions are cached. The renderer token identifies a reply
// in the renderer, never a document or its exceptions in the browser.
struct GenericPolicy {
  std::string url;
  std::string top;
  int64_t top_navigation = 0;
  uint64_t generation = 0;
  bool generichide = false;
  std::vector<std::string> exceptions;

  bool Matches(content::RenderFrameHost& frame,
               const GURL& current_top,
               uint64_t current_generation) const {
    return generation == current_generation &&
           top_navigation == frame.GetOutermostMainFrame()->GetNavigationId() &&
           top == current_top.spec() && url == EffectiveDocumentUrl(&frame).spec();
  }
};

struct PendingPolicy : content::NavigationHandleUserData<PendingPolicy> {
  explicit PendingPolicy(content::NavigationHandle&) {}
  GenericPolicy policy;
  NAVIGATION_HANDLE_USER_DATA_KEY_DECL();
};
NAVIGATION_HANDLE_USER_DATA_KEY_IMPL(PendingPolicy);

struct CommittedPolicy : content::DocumentUserData<CommittedPolicy> {
  explicit CommittedPolicy(content::RenderFrameHost* frame)
      : DocumentUserData(frame) {}
  GenericPolicy policy;
  DOCUMENT_USER_DATA_KEY_DECL();
};
DOCUMENT_USER_DATA_KEY_IMPL(CommittedPolicy);

class DocumentHost : public content::DocumentService<mojom::AdblockHost> {
 public:
  DocumentHost(content::RenderFrameHost& frame,
               mojo::PendingReceiver<mojom::AdblockHost> receiver,
               base::SelfDeletingPassKey key)
      : DocumentService(frame, std::move(receiver), key),
        service_(Service::Get(frame.GetBrowserContext())->GetWeakPtr()) {}
  void CheckRequest(const GURL& url,
                    const std::string& method,
                    uint8_t type,
                    CheckRequestCallback done) override {
    if (!service_ || !url.SchemeIsHTTPOrHTTPS() || url.spec().size() > 16384 ||
        method.size() > 32 || type > 12 || requests_ >= 256) {
      std::move(done).Run(mojom::RequestDecision::New());
      return;
    }
    ++requests_;
    service_->Check(
        url, render_frame_host().GetLastCommittedOrigin().GetURL(), Top(),
        method, type,
        base::BindOnce(&DocumentHost::Checked, weak_factory_.GetWeakPtr(),
                       std::move(done)));
  }
  void GenericSelectors(const std::string& token,
                        const std::vector<std::string>& classes,
                        const std::vector<std::string>& ids,
                        GenericSelectorsCallback done) override {
    if (!service_ || token.size() > 128 || classes.size() + ids.size() > 256 ||
        pending_) {
      std::move(done).Run({});
      return;
    }
    for (const auto* list : {&classes, &ids})
      for (const auto& value : *list) {
        if (value.size() > 256) {
          std::move(done).Run({});
          return;
        }
      }
    pending_ = true;
    // Source, top-level policy, generichide and exceptions come from the bound
    // document. The renderer supplies only bounded DOM identifiers.
    auto& frame = render_frame_host();
    const GURL top = Top();
    auto* data = CommittedPolicy::GetForCurrentDocument(&frame);
    if (data && data->policy.Matches(frame, top, service_->generation())) {
      RunGeneric(top, data->policy, classes, ids, std::move(done));
      return;
    }
    service_->Configure(
        EffectiveDocumentUrl(&frame), top,
        base::BindOnce(&DocumentHost::Configured, weak_factory_.GetWeakPtr(),
                       top, frame.GetOutermostMainFrame()->GetNavigationId(),
                       classes, ids, std::move(done)));
  }

 private:
  // DocumentService deletes itself with the document or its connection.
  ~DocumentHost() override = default;

  void Checked(CheckRequestCallback done, Decision decision) {
    --requests_;
    auto result = mojom::RequestDecision::New();
    switch (decision.kind) {
      case DecisionKind::kBlock:
        result->action = mojom::RequestAction::Block;
        if (service_)
          service_->CountBlocked(render_frame_host().GetGlobalId());
        break;
      case DecisionKind::kReplace:
        result->action = mojom::RequestAction::Replace;
        break;
      case DecisionKind::kRewrite:
        result->action = mojom::RequestAction::Rewrite;
        result->rewritten_url = decision.rewritten_url;
        break;
      default:
        break;
    }
    std::move(done).Run(std::move(result));
  }
  GURL Top() { return TopDocumentUrl(&render_frame_host()); }
  void Configured(GURL top,
                  int64_t top_navigation,
                  std::vector<std::string> classes,
                  std::vector<std::string> ids,
                  GenericSelectorsCallback done,
                  mojom::DocumentConfigPtr config) {
    GenericPolicy policy{config->url.spec(), top.spec(), top_navigation,
                         config->generation, config->generichide,
                         std::move(config->exceptions)};
    auto& frame = render_frame_host();
    if (!service_ || !config->enabled ||
        !policy.Matches(frame, Top(), service_->generation())) {
      pending_ = false;
      std::move(done).Run({});
      return;
    }
    auto* data = CommittedPolicy::GetOrCreateForCurrentDocument(&frame);
    data->policy = std::move(policy);
    RunGeneric(top, data->policy, std::move(classes), std::move(ids),
               std::move(done));
  }
  void RunGeneric(const GURL& top,
                  const GenericPolicy& policy,
                  std::vector<std::string> classes,
                  std::vector<std::string> ids,
                  GenericSelectorsCallback done) {
    if (policy.generichide) {
      pending_ = false;
      std::move(done).Run({});
      return;
    }
    service_->Generic(
        top, std::move(classes), std::move(ids), policy.exceptions,
        base::BindOnce(&DocumentHost::Finished, weak_factory_.GetWeakPtr(),
                       policy.generation, std::move(done)));
  }
  void Finished(uint64_t generation,
                GenericSelectorsCallback done,
                std::vector<std::string> selectors) {
    pending_ = false;
    if (!service_ || service_->generation() != generation)
      selectors.clear();
    std::move(done).Run(std::move(selectors));
  }
  base::WeakPtr<Service> service_;
  bool pending_ = false;
  unsigned requests_ = 0;
  base::WeakPtrFactory<DocumentHost> weak_factory_{this};
};
}  // namespace

void PrepareGenericPolicy(content::NavigationHandle& nav,
                          const GURL& top,
                          mojom::DocumentConfig& config) {
  auto exceptions = std::exchange(config.exceptions, {});
  if (!config.enabled || config.generichide ||
      config.url.spec().size() + top.spec().size() > 32768)
    return;
  auto* data = PendingPolicy::GetOrCreateForNavigationHandle(nav);
  const int64_t top_navigation =
      nav.IsInOutermostMainFrame()
          ? nav.GetNavigationId()
          : nav.GetRenderFrameHost()->GetOutermostMainFrame()->GetNavigationId();
  data->policy = {config.url.spec(), top.spec(), top_navigation,
                  config.generation, false, std::move(exceptions)};
}

void CommitGenericPolicy(content::NavigationHandle& nav) {
  if (auto* data = PendingPolicy::GetForNavigationHandle(nav)) {
    auto* committed =
        CommittedPolicy::GetOrCreateForCurrentDocument(nav.GetRenderFrameHost());
    committed->policy = std::move(data->policy);
  }
}

void BindDocumentHost(content::RenderFrameHost* frame,
                      mojo::PendingReceiver<mojom::AdblockHost> receiver) {
  if (base::FeatureList::IsEnabled(kMerlinAdblock))
    if (Service::Get(frame->GetBrowserContext()))
      base::MakeSelfDeleting<DocumentHost>(*frame, std::move(receiver));
}
}  // namespace merlin_adblock
