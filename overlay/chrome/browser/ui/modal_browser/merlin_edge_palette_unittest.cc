// Copyright 2026 The Merlin Authors
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

#include "chrome/browser/ui/modal_browser/merlin_edge_palette.h"

#include <algorithm>
#include <cstdint>
#include <optional>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"
#include "third_party/skia/include/core/SkImageInfo.h"
#include "third_party/skia/include/core/SkPixmap.h"

namespace modal_browser {
namespace {

// Keep the full ordered histogram as an independent reference in tests.
std::optional<SkColor> Histogram(const SkPixmap& image) {
  struct Bucket {
    uint32_t count = 0, r = 0, g = 0, b = 0;
  };
  std::vector<Bucket> buckets(4096);
  uint32_t total = 0;
  for (int y = 0; y < image.height(); ++y) {
    for (int x = 0; x < image.width(); ++x) {
      const SkColor pixel = image.getColor(x, y);
      if (SkColorGetA(pixel) < 250) {
        continue;
      }
      const auto r = SkColorGetR(pixel);
      const auto g = SkColorGetG(pixel);
      const auto b = SkColorGetB(pixel);
      auto& slot = buckets[(r >> 4) << 8 | (g >> 4) << 4 | (b >> 4)];
      ++slot.count;
      slot.r += r;
      slot.g += g;
      slot.b += b;
      ++total;
    }
  }
  const Bucket& best = *std::ranges::max_element(buckets, {}, &Bucket::count);
  if (!total || best.count * 100 < total * 45) {
    return std::nullopt;
  }
  return SkColorSetRGB(best.r / best.count, best.g / best.count,
                       best.b / best.count);
}

TEST(EdgePalette, AlphaThresholdAndBucketMean) {
  SkPMColor row[] = {
      SkPreMultiplyColor(0xff102030), SkPreMultiplyColor(0xff1f2f3f),
      SkPreMultiplyColor(0xf9ffffff), SkPreMultiplyColor(0xf9ffffff),
      SkPreMultiplyColor(0xf9ffffff)};
  SkPixmap image(SkImageInfo::MakeN32Premul(5, 1), row, sizeof(row));
  EXPECT_EQ(PageEdgeMainColor(image), 0xff172737u);
  std::ranges::fill(row, SkPreMultiplyColor(0xfa000000));
  EXPECT_EQ(PageEdgeMainColor(image), SK_ColorBLACK);
  std::ranges::fill(row, SkPreMultiplyColor(SK_ColorTRANSPARENT));
  EXPECT_FALSE(PageEdgeMainColor(image));
}

TEST(EdgePalette, TieAfterCancellationAndExactCutoff) {
  std::vector<SkPMColor> row(20, SkPreMultiplyColor(SK_ColorRED));
  SkPixmap image(SkImageInfo::MakeN32Premul(20, 1), row.data(),
                 row.size() * sizeof(SkPMColor));
  std::fill(row.begin() + 9, row.begin() + 18,
            SkPreMultiplyColor(SK_ColorBLUE));
  std::fill(row.begin() + 18, row.end(), SkPreMultiplyColor(SK_ColorGREEN));
  EXPECT_EQ(PageEdgeMainColor(image), SK_ColorBLUE);
  std::ranges::reverse(row);
  EXPECT_EQ(PageEdgeMainColor(image), SK_ColorBLUE);
  row[2] = SkPreMultiplyColor(SK_ColorGREEN);
  EXPECT_EQ(PageEdgeMainColor(image), SK_ColorRED);
  row.back() = SkPreMultiplyColor(SK_ColorGREEN);
  EXPECT_FALSE(PageEdgeMainColor(image));
}

TEST(EdgePalette, MatchesHistogramOnMixedAndOversizedBands) {
  for (int rows : {kPageEdgeRows, kPageEdgeRows + 1}) {
    std::vector<SkPMColor> pixels(kPageEdgeColumns * rows);
    SkPixmap image(SkImageInfo::MakeN32Premul(kPageEdgeColumns, rows),
                   pixels.data(), kPageEdgeColumns * sizeof(SkPMColor));
    for (size_t red = 0; red <= pixels.size(); ++red) {
      for (size_t i = 0; i < pixels.size(); ++i) {
        const auto color = i < red ? SkColorSetRGB(240 + i % 16, 5, 0)
                           : i % 3 ? SK_ColorBLUE
                                   : SK_ColorGREEN;
        pixels[i] = SkPreMultiplyColor(color);
      }
      std::ranges::rotate(pixels, pixels.begin() + red / 2);
      EXPECT_EQ(PageEdgeMainColor(image), Histogram(image))
          << rows << " rows, red " << red;
    }
  }
}

}  // namespace
}  // namespace modal_browser
