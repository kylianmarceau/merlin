// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#ifndef CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EDGE_PALETTE_H_
#define CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EDGE_PALETTE_H_

#include <optional>

#include "third_party/skia/include/core/SkColor.h"

class SkPixmap;

namespace modal_browser {

inline constexpr int kPageEdgeColumns = 64;
inline constexpr int kPageEdgeRows = 8;

// Average the most common colour bucket if it covers enough of the
// opaque pixels for the toolbar to continue that colour.
std::optional<SkColor> PageEdgeMainColor(const SkPixmap& bitmap);

}  // namespace modal_browser

#endif  // CHROME_BROWSER_UI_MODAL_BROWSER_MERLIN_EDGE_PALETTE_H_
