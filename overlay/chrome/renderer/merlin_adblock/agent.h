#ifndef CHROME_RENDERER_MERLIN_ADBLOCK_AGENT_H_
#define CHROME_RENDERER_MERLIN_ADBLOCK_AGENT_H_
#include <deque>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/span.h"
#include "base/memory/weak_ptr.h"
#include "base/timer/timer.h"
#include "components/merlin_adblock/common/adblock.mojom.h"
#include "content/public/renderer/render_frame_observer.h"
#include "content/public/renderer/render_frame_observer_tracker.h"
#include "mojo/public/cpp/bindings/associated_receiver_set.h"
#include "mojo/public/cpp/bindings/remote.h"
#include "third_party/blink/public/common/tokens/tokens.h"
#include "third_party/blink/public/web/web_document.h"

namespace blink {
class WebString;
}
namespace mojo {
class BinderMap;
}
namespace merlin_adblock {
void RegisterProcessBinders(mojo::BinderMap* binders);
class Agent : public content::RenderFrameObserver,
              public content::RenderFrameObserverTracker<Agent>,
              public mojom::AdblockAgent {
 public:
  explicit Agent(content::RenderFrame* frame);
  ~Agent() override;
  void CheckRequest(GURL url,
                    std::string method,
                    uint8_t type,
                    base::OnceCallback<void(mojom::RequestDecisionPtr)> done);
  // Publishes this document's request policy for off-main-thread throttles.
  void UpdateRequestPolicy(bool service_worker_controlled);
  // Newly seen DOM class/id names from the isolated cosmetic helper.
  void ReceiveIdentifiers(std::string_view json);
  void Prepare(mojom::DocumentConfigPtr configuration,
               PrepareCallback done) override;
  void QueueForCommit(mojom::DocumentConfigPtr configuration) override;
  void SetHidden(const std::vector<std::string>& selectors) override;
  void SetLook(const std::string& look, float text_zoom) override;
  void DidCreateNewDocument() override;
  void DidCreateScriptContext(v8::Local<v8::Context> context,
                              int world) override;
  void DidCreateDocumentElement() override;
  void DidFinishSameDocumentNavigation() override;
  void OnDestruct() override;

 private:
  void Bind(mojo::PendingAssociatedReceiver<mojom::AdblockAgent> receiver);
  void FlushGeneric();
  void EnsureCosmeticHelper(bool generic_only);
  void CollectIdentifiers(const std::string& token,
                          base::span<const blink::WebString> classes,
                          base::span<const blink::WebString> ids);
  void EnsureHost();
  void InheritInitialConfiguration();
  void ReuseParentRulesIfIdentical();
  void SetCachePartition();
  void InsertInitialSelectors();
  void InsertSelectors(const std::vector<std::string>& selectors, bool initial);
  void GenericReceived(std::string token,
                       const std::vector<std::string>& selectors);
  mojom::DocumentConfigPtr pending_;
  mojom::DocumentConfigPtr current_;
  struct CosmeticRules;
  std::shared_ptr<const CosmeticRules> rules_;
  mojo::AssociatedReceiverSet<mojom::AdblockAgent> receivers_;
  bool injected_ = false;
  bool helper_installed_ = false;
  bool generic_pending_ = false;
  // Initial selectors are already unique and sorted in CosmeticRules.
  size_t initial_selector_count_ = 0;
  std::set<std::string> additional_selectors_;
  size_t css_bytes_ = 0;
  // What the person hid on this page, while any is.
  std::optional<blink::WebStyleSheetKey> hidden_sheet_;
  // How they made its site look, while they did.
  std::optional<blink::WebStyleSheetKey> look_sheet_;
  const blink::LocalFrameToken token_;
  std::deque<std::string> queued_classes_;
  std::deque<std::string> queued_ids_;
  base::OneShotTimer helper_timer_;
  mojo::Remote<mojom::AdblockHost> host_;
  base::WeakPtrFactory<Agent> weak_factory_{this};
};
}  // namespace merlin_adblock
#endif
