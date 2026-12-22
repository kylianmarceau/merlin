// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_edge_palette.h"

#include <array>
#include <cstdint>
#include <utility>

#include "third_party/skia/include/core/SkPixmap.h"

namespace modal_browser {

std::optional<SkColor> PageEdgeMainColor(const SkPixmap& bitmap) {
  // Cancel triples of distinct buckets. A bucket with more than a third
  // of the opaque pixels must survive in one of the two remaining slots.
  constexpr int kMajorityPercent = 45;
  static_assert(3 * kMajorityPercent > 100);
  constexpr SkColor kMask = 0x00f0f0f0;  // 16 levels per channel.
  std::array<SkColor, kPageEdgeColumns * kPageEdgeRows> pixels;
  SkColor a = 0, b = 0;
  uint32_t first = 0, second = 0, total = 0;
  auto visit = [&](auto accept) {
    for (int y = 0; y < bitmap.height(); ++y) {
      for (int x = 0; x < bitmap.width(); ++x) {
        const SkColor pixel = bitmap.getColor(x, y);
        if (SkColorGetA(pixel) >= 250) {
          accept(pixel);
        }
      }
    }
  };
  visit([&](SkColor pixel) {
    if (total < pixels.size()) {
      pixels[total] = pixel;
    }
    ++total;
    const SkColor key = pixel & kMask;
    if (first && a == key) {
      ++first;
    } else if (second && b == key) {
      ++second;
    } else if (!first) {
      a = key;
      first = 1;
    } else if (!second) {
      b = key;
      second = 1;
    } else {
      --first;
      --second;
    }
  });
  if (!first && !second) {
    return std::nullopt;
  }

  // Count both candidates exactly, including canceled votes. On a tie
  // preserve the lower RGB bucket as in the original ordered histogram.
  if (b < a) {
    std::swap(a, b);
  }
  struct Bucket {
    uint32_t count = 0, r = 0, g = 0, b = 0;
  };
  Bucket low, high;
  auto tally = [&](SkColor pixel) {
    const SkColor key = pixel & kMask;
    if (key != a && key != b) {
      return;
    }
    auto& bucket = key == a ? low : high;
    ++bucket.count;
    bucket.r += SkColorGetR(pixel);
    bucket.g += SkColorGetG(pixel);
    bucket.b += SkColorGetB(pixel);
  };
  // Keep the normal 64 x 8 readback in 2 KiB to avoid a second Skia
  // conversion. A larger result still uses bounded scratch space.
  if (total <= pixels.size()) {
    for (uint32_t i = 0; i < total; ++i) {
      tally(pixels[i]);
    }
  } else {
    visit(tally);
  }
  const Bucket& best = low.count >= high.count ? low : high;
  if (best.count * 100 < total * kMajorityPercent) {
    return std::nullopt;
  }
  return SkColorSetRGB(best.r / best.count, best.g / best.count,
                       best.b / best.count);
}

}  // namespace modal_browser
