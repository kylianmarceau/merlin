// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_page_color.h"

#include "base/functional/bind.h"
#include "base/time/time.h"
#include "base/trace_event/trace_event.h"
#include "chrome/browser/ui/modal_browser/merlin_edge_palette.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/browser_task_traits.h"
#include "content/public/browser/browser_thread.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/weak_document_ptr.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/visibility.h"
#include "content/public/browser/web_contents.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/size.h"

namespace modal_browser {
namespace {
// The band read across the top of the page, in view points. Tall enough that
// a thin coloured rule above a white header doesn't decide the colour, short
// enough to stay inside a site's header bar.
constexpr int kBand = 20;
}  // namespace

PageEdgeColor::PageEdgeColor(content::WebContents* contents)
    : content::WebContentsUserData<PageEdgeColor>(*contents) {}
PageEdgeColor::~PageEdgeColor() = default;

// static
std::optional<SkColor> PageEdgeColor::Get(content::WebContents* contents) {
  auto* data = contents ? FromWebContents(contents) : nullptr;
  return data ? data->color_ : std::nullopt;
}

// static
void PageEdgeColor::PageChanged(content::WebContents* contents) {
  if (auto* data = contents ? FromWebContents(contents) : nullptr) data->stale_ = true;
}

// static
bool PageEdgeColor::Sample(content::WebContents* contents, base::RepeatingClosure changed) {
  if (!contents || contents->GetVisibility() != content::Visibility::VISIBLE) return false;
  auto* view = contents->GetRenderWidgetHostView();
  if (!view || !view->IsSurfaceAvailableForCopy()) return false;
  const gfx::Size size = view->GetViewBounds().size();
  if (size.width() < kPageEdgeColumns || size.height() < kBand) return false;
  auto* data = GetOrCreateForWebContents(contents);
  if (data->reading_) return false;
  TRACE_EVENT_INSTANT("browser", "Merlin.Shell.SampleEdge");
  data->reading_ = true;
  // The read describes this document: one that arrives after the page has
  // navigated is dropped, so the next page never takes the last one's colour.
  content::WeakDocumentPtr document = contents->GetPrimaryMainFrame()->GetWeakDocumentPtr();
  // Counted where the copy arrives; only the result goes back to the UI thread.
  view->CopyFromSurface(
      gfx::Rect(0, 0, size.width(), kBand), gfx::Size(kPageEdgeColumns, kPageEdgeRows), base::Seconds(1),
      base::BindOnce(
          [](base::WeakPtr<PageEdgeColor> self, base::RepeatingClosure changed,
             content::WeakDocumentPtr document, const content::CopyFromSurfaceResult& result) {
            const bool read = result.has_value() && !result->bitmap.drawsNothing();
            const std::optional<SkColor> color =
                read ? PageEdgeMainColor(result->bitmap.pixmap()) : std::nullopt;
            content::GetUIThreadTaskRunner({})->PostTask(
                FROM_HERE, base::BindOnce(
                               [](base::WeakPtr<PageEdgeColor> self, base::RepeatingClosure changed,
                                  content::WeakDocumentPtr document, bool read, std::optional<SkColor> color) {
                                 if (!self) return;
                                 self->reading_ = false;
                                 content::RenderFrameHost* frame = document.AsRenderFrameHostIfValid();
                                 if (!frame || frame != self->GetWebContents().GetPrimaryMainFrame()) return;
                                 if (read) self->OnSampled(std::move(changed), color);
                               },
                               self, std::move(changed), std::move(document), read, color));
          },
          data->weak_factory_.GetWeakPtr(), std::move(changed), std::move(document)));
  return true;
}

void PageEdgeColor::OnSampled(base::RepeatingClosure changed, std::optional<SkColor> color) {
  // A page whose edge has no main colour keeps the last one, unless that
  // belonged to the page before.
  const std::optional<SkColor> next = color ? color : (stale_ ? std::nullopt : color_);
  stale_ = false;
  if (next == color_) return;
  color_ = next;
  changed.Run();
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(PageEdgeColor);

}  // namespace modal_browser
