#ifndef CHROME_BROWSER_MERLIN_ADBLOCK_DOCUMENT_HOST_H_
#define CHROME_BROWSER_MERLIN_ADBLOCK_DOCUMENT_HOST_H_
#include "components/merlin_adblock/common/adblock.mojom.h"
#include "mojo/public/cpp/bindings/pending_receiver.h"
namespace content {
class NavigationHandle;
class RenderFrameHost;
}
namespace merlin_adblock {
// Move browser-only exceptions with the navigation, then attach them only to
// its committed document. Inherited initial documents use the normal lookup.
void PrepareGenericPolicy(content::NavigationHandle& nav,
                          const GURL& top,
                          mojom::DocumentConfig& config);
void CommitGenericPolicy(content::NavigationHandle& nav);
void BindDocumentHost(content::RenderFrameHost* frame,
                      mojo::PendingReceiver<mojom::AdblockHost> receiver);
}
#endif
